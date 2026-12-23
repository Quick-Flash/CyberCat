//! Phone time: how much is left before the cats sulk, app limits, good apps, and bedtime.
#![cfg_attr(not(target_os = "android"), allow(dead_code, unused_imports))]

use crate::*;
use std::rc::Rc;

/// Smaller steps up to an hour, larger ones above it.
fn less(minutes: u32) -> u32 {
    minutes
        .saturating_sub(if minutes <= 60 { 5 } else { 15 })
        .max(5)
}

fn more(minutes: u32) -> u32 {
    (minutes + if minutes < 60 { 5 } else { 15 }).min(1440)
}

fn minutes(count: u32) -> String {
    if count == 1 {
        "1 minute".to_owned()
    } else {
        format!("{count} minutes")
    }
}

/// The limit that runs out first today, and what happens then.
fn headline(limits: &LimitsState) -> (String, String) {
    if !limits.access || !limits.enabled {
        return (
            "Tracking is off".into(),
            "Your cats ignore phone use until you turn it on.".into(),
        );
    }
    let Some(app) = limits
        .apps
        .iter()
        .filter(|app| !app.goal)
        .min_by_key(|app| app.daily.saturating_sub(app.used))
    else {
        return (
            "No limits yet".into(),
            "Add an app you want to use less.".into(),
        );
    };
    if limits.bed_now {
        return (
            "It's bedtime".into(),
            format!(
                "Open a limited app before {}:00 and your cats sulk.",
                limits.bed_end
            ),
        );
    }
    match app.daily.saturating_sub(app.used) {
        0 => (
            format!("{} is used up today", app.label),
            "Open it again and your cats sulk.".into(),
        ),
        left if app.session < left => (
            format!("{} of {} left", minutes(left), app.label),
            format!(
                "Your cats sulk after that, or after {} in one sitting.",
                minutes(app.session)
            ),
        ),
        left => (
            format!("{} of {} left", minutes(left), app.label),
            "After that, your cats sulk.".into(),
        ),
    }
}

/// The week's days with minutes, oldest first, today last. A day the phone kept nothing for has none.
struct WeekDay {
    letter: &'static str,
    minutes: Option<u32>,
    /// Every limit was kept.
    good: Option<bool>,
}

/// Minutes in one app, or in every limited app.
fn week(limits: &LimitsState, today: u32, package: Option<&str>) -> Vec<WeekDay> {
    let counts = |name: &str| match package {
        Some(package) => name == package,
        None => limits
            .apps
            .iter()
            .any(|app| !app.goal && app.package == name),
    };
    let limited = limits.apps.iter().any(|app| !app.goal);
    (0..7)
        .map(|index| {
            let day = today + index - 6;
            // 1 January 1970 was a Thursday.
            let letter = ["M", "T", "W", "T", "F", "S", "S"][(day as usize + 3) % 7];
            if index == 6 {
                let used = limits
                    .apps
                    .iter()
                    .filter(|app| counts(&app.package))
                    .map(|app| app.used)
                    .sum();
                return WeekDay {
                    letter,
                    minutes: Some(used),
                    good: limited.then_some(limits.over_ms < 60_000),
                };
            }
            let past = limits.history.iter().find(|past| past.day == day);
            WeekDay {
                letter,
                minutes: past.map(|past| {
                    past.apps
                        .iter()
                        .filter(|(name, _)| counts(name))
                        .map(|(_, used)| used)
                        .sum()
                }),
                good: past.and_then(|past| past.good),
            }
        })
        .collect()
}

/// Average of the finished days.
fn average(week: &[WeekDay]) -> Option<u32> {
    let past: Vec<u32> = week[..6].iter().filter_map(|day| day.minutes).collect();
    (!past.is_empty()).then(|| past.iter().sum::<u32>() / past.len() as u32)
}

/// A day from midnight as (percent of it, bedtime or not).
fn day_parts(start: u32, end: u32) -> [(f32, bool); 3] {
    let night = start > end;
    let (first, second) = (start.min(end), start.max(end));
    [
        (first, night),
        (second - first, !night),
        (24 - second, night),
    ]
    .map(|(hours, night)| (hours as f32 / 0.24, night))
}

#[cfg(not(target_os = "android"))]
#[component]
pub fn PhoneTime(
    token: RwSignal<Option<String>, LocalStorage>,
    tick: RwSignal<Instant, LocalStorage>,
) -> impl IntoView {
    let _ = (token, tick);
    view! { text(class="hint") {"App limits run on Android."} }
}

#[cfg(target_os = "android")]
#[component]
pub fn PhoneTime(
    token: RwSignal<Option<String>, LocalStorage>,
    tick: RwSignal<Instant, LocalStorage>,
) -> impl IntoView {
    let message = use_local_context::<State>().expect("app state").message;
    let limits = RwSignal::new_local(LimitsState::default());
    limits_command(limits, message, serde_json::json!({"op": "get"}));
    // Picks up Usage Access granted in Android settings and today's minutes.
    let timer = set_interval(Duration::from_secs(3), move || {
        limits_command(limits, message, serde_json::json!({"op": "get"}))
    });
    on_cleanup_local(move || drop(timer));
    // The app whose limit or goal is open.
    let editing = RwSignal::new_local(None::<String>);
    // The last app removed, to put back.
    let removed = RwSignal::new_local(None::<LimitApp>);
    view! {
        if move ||editing.with(Option::is_none) {
            scroll(class="page") {column(class="screen") {Overview(limits=limits,message=message,token=token,editing=editing,removed=removed,tick=tick)}}
        } else {
            scroll(class="page") {column(class="screen") {EditApp(limits=limits,message=message,editing=editing,removed=removed)}}
        }
    }
}

#[cfg(target_os = "android")]
#[component]
fn Overview(
    limits: RwSignal<LimitsState, LocalStorage>,
    message: RwSignal<String, LocalStorage>,
    token: RwSignal<Option<String>, LocalStorage>,
    editing: RwSignal<Option<String>, LocalStorage>,
    removed: RwSignal<Option<LimitApp>, LocalStorage>,
    tick: RwSignal<Instant, LocalStorage>,
) -> impl IntoView {
    let state = use_local_context::<State>().expect("app state");
    let (status, portraits) = (state.status, state.portraits);
    // Some(true) while picking a good app, Some(false) while picking a limit.
    let picking = RwSignal::new_local(None::<bool>);
    let choices = RwSignal::new_local(Vec::<Launchable>::new());
    let filter = RwSignal::new_local(String::new());
    let open_picker = move |goal: bool| match scanner::limits(r#"{"op":"apps"}"#).and_then(|json| {
        serde_json::from_str::<Vec<Launchable>>(&json).map_err(|error| error.to_string())
    }) {
        Ok(apps) => {
            choices.set(apps);
            filter.set(String::new());
            picking.set(Some(goal));
        }
        Err(error) => message.set(error),
    };
    let shown = move || {
        let filter = filter.get().to_lowercase();
        let limited = limits.with(|l| {
            l.apps
                .iter()
                .map(|app| app.package.clone())
                .collect::<Vec<_>>()
        });
        choices.with(|apps| {
            apps.iter()
                .filter(|app| {
                    !limited.contains(&app.package) && app.label.to_lowercase().contains(&filter)
                })
                .take(30)
                .cloned()
                .collect::<Vec<_>>()
        })
    };
    let rows = move |goal: bool| {
        limits.with(|l| {
            l.apps
                .iter()
                .filter(|app| app.goal == goal)
                .map(|app| (app.package.clone(), app.label.clone()))
                .collect::<Vec<_>>()
        })
    };
    let has_limits = move || limits.with(|l| l.apps.iter().any(|app| !app.goal));
    let cats = move || 0..status.with(|s| s.as_ref().map_or(0, |s| s.cats.len().min(3)));
    let last_update = state.last_update;
    let sulking = Memo::new(move |_| cats::sulk_line(status, last_update, tick.get()));
    view! {
        text(class="title") {"Phone time"}
        column(class="deck") {
            text(class="deck-title") {{move ||limits.with(headline).0}}
            text(class="deck-label") {{move ||limits.with(headline).1}}
            if move ||!cats().is_empty() {
                row(class="faces") {
                    for index in move ||cats(), key=|index: &usize|*index {
                        cats::Portrait(status=status,portraits=portraits,index=index,small=true)
                    }
                    text(class="section grow") {{move ||sulking.get().unwrap_or_else(|| "Calm".to_owned())}}
                }
            }
        }
        if move ||token.with(Option::is_none) {
            text(class="callout") {"Your cat can't hear about apps yet. Set it up once from Setup → Set up a CyberCat."}
        }
        if move ||!message.with(String::is_empty) {
            text(class="message") {{move ||message.get()}}
        }
        if move ||removed.with(Option::is_some) {
            row(class="message toggle-row") {
                text(class="grow") {{move ||removed.with(|app| app.as_ref().map(|app| format!("{} removed", app.label)).unwrap_or_default())}}
                Button(variant=ButtonVariant::Secondary,class="fit",on:click=move |_| if let Some(app) = removed.get_untracked() {
                    limits_command(limits, message, save_command(&app.package, app.goal, app.daily, app.session));
                    removed.set(None);
                }) {"Undo"}
            }
        }
        column(class="card") {
            if move ||!limits.with(|l| l.access) {
                text(class="hint") {"CyberCat needs Usage Access to see which app is open. Nothing leaves your phone."}
                Button(on:click=move |_| limits_command(limits, message, serde_json::json!({"op": "access"}))) {"Allow usage access"}
            } else {
                row(class="toggle-row") {
                    column(class="grow") {
                        text(class="section") {"App tracking"}
                        text(class="hint") {"Only while the screen is on"}
                    }
                    Switch(a11y:label="App tracking",checked=Binding::controlled(Signal::derive_local(move ||limits.with(|l| l.enabled)), move |on: bool| {
                        limits_command(limits, message, serde_json::json!({"op": "enable", "on": on}));
                    }))
                }
            }
        }
        text(class="section") {"Limits"}
        if move ||rows(false).is_empty() {
            text(class="hint") {"No limits yet."}
        }
        for row in move ||rows(false), key=|row: &(String, String)|row.clone() {
            AppRow(limits=limits,editing=editing,package=row.0,label=row.1)
        }
        if move ||has_limits() {
            WeekCard(limits=limits,package=None,title="This week",hint="All limited apps together")
        }
        text(class="section") {"Good apps"}
        if move ||rows(true).is_empty() {
            text(class="hint") {"No good apps yet. Pick one you want to use more, and a daily goal."}
        }
        for row in move ||rows(true), key=|row: &(String, String)|row.clone() {
            AppRow(limits=limits,editing=editing,package=row.0,label=row.1)
        }
        if move ||picking.get().is_none() {
            row(class="button-row") {
                Button(variant=ButtonVariant::Secondary,on:click=move |_|open_picker(false)) {"Add a limit"}
                Button(variant=ButtonVariant::Secondary,on:click=move |_|open_picker(true)) {"Add a good app"}
            }
        } else {
            column(class="card") {
                row(class="toggle-row") {
                    text(class="section grow") {{move ||if picking.get() == Some(true) {"Add a good app"} else {"Add a limit"}}}
                    Button(variant=ButtonVariant::Ghost,class="fit",on:click=move |_|picking.set(None)) {"Cancel"}
                }
                Input(value=filter,label="Search apps",placeholder="Search apps")
                for app in move ||shown(), key=|app: &Launchable|app.package.clone() {
                    Button(variant=ButtonVariant::Ghost,class="app-choice",on:click={
                        let package = app.package.clone();
                        move |_| {
                            let command = if picking.get_untracked() == Some(true) {
                                serde_json::json!({"op": "goal", "package": package, "daily": 20})
                            } else {
                                serde_json::json!({"op": "set", "package": package, "session": 20, "daily": 60})
                            };
                            limits_command(limits, message, command);
                            picking.set(None);
                            // Straight on to choosing the minutes.
                            if limits.with_untracked(|l| l.apps.iter().any(|app| app.package == package)) {
                                editing.set(Some(package.clone()));
                            }
                        }
                    }) {{app.label.clone()}}
                }
            }
        }
        BedtimeCard(limits=limits,message=message)
        cats::StreakCard(limits=limits)
    }
}

fn save_command(package: &str, goal: bool, daily: u32, session: u32) -> serde_json::Value {
    if goal {
        serde_json::json!({"op": "goal", "package": package, "daily": daily})
    } else {
        serde_json::json!({"op": "set", "package": package, "session": session, "daily": daily})
    }
}

/// Seven bars, today last: gold when every limit was kept, red when not.
#[cfg(target_os = "android")]
#[component]
fn WeekCard(
    limits: RwSignal<LimitsState, LocalStorage>,
    package: Option<String>,
    title: &'static str,
    hint: &'static str,
) -> impl IntoView {
    const BAR: u32 = 72;
    // Height, minutes, colour class and letter of each day; the average.
    let days = Memo::new(move |_| {
        limits.with(|l| {
            let week = week(l, l.today, package.as_deref());
            let most = week
                .iter()
                .filter_map(|day| day.minutes)
                .max()
                .unwrap_or(0)
                .max(1);
            let bars: Vec<(u32, String, Option<bool>, &'static str)> = week
                .iter()
                .map(|day| {
                    let height = day
                        .minutes
                        .map_or(2, |minutes| (minutes * BAR / most).max(4));
                    (
                        height,
                        day.minutes
                            .map_or_else(|| "–".to_owned(), |minutes| minutes.to_string()),
                        day.good,
                        day.letter,
                    )
                })
                .collect();
            (bars, average(&week))
        })
    });
    let bars = (0..7usize).map(|index| {
        let day = move || days.with(|days| days.0[index].clone());
        view! {
            column(class="stair") {
                text(class="week-minutes") {{move ||day().1}}
                box(class="week-bar",class:week-good=move ||day().2 == Some(true),class:week-bad=move ||day().2 == Some(false),style=Signal::derive_local(move ||Some(format!("height: {}px;", day().0)))) {}
                text(class="week-letter",class:week-today=index == 6) {{move ||day().3}}
            }
        }
    }).collect::<Vec<_>>();
    view! {
        column(class="card") {
            text(class="section") {{title}}
            text(class="hint") {{move ||days.with(|days| match days.1 {
                Some(average) => format!("{hint}. {average} min on an average day."),
                None => format!("{hint}. Earlier days fill in from tomorrow."),
            })}}
            row(class="stairs") {{bars}}
            row(class="week-key") {
                box(class="week-dot week-good") {}
                text(class="hint") {"Limits kept"}
                box(class="week-dot week-bad") {}
                text(class="hint") {"Went over"}
            }
        }
    }
}

/// One app's minutes today against its limit or goal.
#[cfg(target_os = "android")]
#[component]
fn AppRow(
    limits: RwSignal<LimitsState, LocalStorage>,
    editing: RwSignal<Option<String>, LocalStorage>,
    package: String,
    label: String,
) -> impl IntoView {
    let wanted = package.clone();
    // Used, out of, good app, goal met.
    let app = Memo::new(move |_| {
        limits.with(|l| {
            l.apps
                .iter()
                .find(|app| app.package == wanted)
                .map_or((0, 1, false, false), |app| {
                    (app.used, app.daily.max(1), app.goal, app.met)
                })
        })
    });
    let percent = move || (app.get().0 * 100 / app.get().1).min(100);
    let full = move || !app.get().2 && percent() >= 100;
    let near = move || !app.get().2 && (75..100).contains(&percent());
    let good = move || !full() && !near();
    let note = move || match app.get() {
        (_, _, true, true) => "Goal met today".to_owned(),
        (used, goal, true, _) if used >= goal => "Goal reached".to_owned(),
        (used, goal, true, _) => format!("{} min to go", goal - used),
        (used, daily, ..) => format!("{used} of {daily} min"),
    };
    view! {
        column(class="card") {
            row(class="toggle-row") {
                column(class="grow") {
                    text(class="section") {{label}}
                    text(class="hint") {{note}}
                }
                Button(variant=ButtonVariant::Secondary,class="fit",on:click=move |_|editing.set(Some(package.clone()))) {"Change"}
            }
            box(class="limit-track") {box(class="meter-fill",class:level-good=good,class:level-low=near,class:level-critical=full,style=Signal::derive_local(move ||Some(format!("width: {}%;",percent())))) {}}
        }
    }
}

/// One end of a stepper: a tap is one step, holding it down keeps stepping.
#[cfg(target_os = "android")]
#[component]
fn StepButton(name: String, sign: &'static str, step: Rc<dyn Fn()>) -> impl IntoView {
    const EVERY: Duration = Duration::from_millis(150);
    const HOLD_TICKS: u32 = 3;
    // Set while a finger is down; the count tells whether it became a hold, so its click is not one more step.
    let timer = Rc::new(std::cell::RefCell::new(None));
    let ticks = Rc::new(std::cell::Cell::new(0u32));
    let press = {
        let (timer, ticks, step) = (timer.clone(), ticks.clone(), step.clone());
        move || {
            ticks.set(0);
            let (ticks, step) = (ticks.clone(), step.clone());
            *timer.borrow_mut() = Some(set_interval(EVERY, move || {
                ticks.set(ticks.get() + 1);
                if ticks.get() >= HOLD_TICKS {
                    step();
                }
            }));
        }
    };
    let release = move || drop(timer.borrow_mut().take());
    let (up, cancel, leave) = (release.clone(), release.clone(), release.clone());
    on_cleanup_local(release);
    view! {
        Button(class="step",a11y:label=name,
            on:pointer_down=move |_|press(),
            on:pointer_up=move |_|up(),
            on:pointer_cancel=move |_|cancel(),
            on:pointer_leave=move |_|leave(),
            on:click=move |_|if ticks.replace(0) < HOLD_TICKS { step() }) {{sign}}
    }
}

#[cfg(target_os = "android")]
#[component]
fn Stepper(
    value: Signal<String, LocalStorage>,
    name: &'static str,
    on_less: Rc<dyn Fn()>,
    on_more: Rc<dyn Fn()>,
) -> impl IntoView {
    view! {
        row(class="stepper") {
            StepButton(name=format!("{name}: less"),sign="−",step=on_less)
            text(class="stepper-value") {{move ||value.get()}}
            StepButton(name=format!("{name}: more"),sign="+",step=on_more)
        }
    }
}

#[cfg(target_os = "android")]
#[component]
fn MinutesCard(
    title: &'static str,
    hint: &'static str,
    value: RwSignal<u32, LocalStorage>,
) -> impl IntoView {
    view! {
        column(class="card") {
            text(class="section") {{title}}
            text(class="hint") {{hint}}
            Stepper(value=Signal::derive_local(move ||format!("{} min", value.get())),name=title,on_less=Rc::new(move ||value.update(|v| *v = less(*v))),on_more=Rc::new(move ||value.update(|v| *v = more(*v))))
        }
    }
}

#[cfg(target_os = "android")]
#[component]
fn EditApp(
    limits: RwSignal<LimitsState, LocalStorage>,
    message: RwSignal<String, LocalStorage>,
    editing: RwSignal<Option<String>, LocalStorage>,
    removed: RwSignal<Option<LimitApp>, LocalStorage>,
) -> impl IntoView {
    let package = editing.get_untracked().unwrap_or_default();
    let (label, session, daily, goal) = limits.with_untracked(|l| {
        l.apps
            .iter()
            .find(|app| app.package == package)
            .map_or((package.clone(), 20, 60, false), |app| {
                (app.label.clone(), app.session, app.daily, app.goal)
            })
    });
    let session = RwSignal::new_local(session);
    let daily = RwSignal::new_local(daily);
    let wanted = package.clone();
    let used = move || {
        limits.with(|l| {
            l.apps
                .iter()
                .find(|app| app.package == wanted)
                .map_or(0, |app| app.used)
        })
    };
    let (remove, history) = (package.clone(), package.clone());
    view! {
        row(class="toggle-row") {
            Button(variant=ButtonVariant::Secondary,class="fit",on:click=move |_|editing.set(None)) {"‹ Phone time"}
        }
        text(class="title") {{label}}
        text(class="connection") {{move ||format!("{} used today", minutes(used()))}}
        if move ||goal {
            MinutesCard(title="Daily goal",hint="Reach it and your cats get happier",value=daily)
        } else {
            MinutesCard(title="Each day",hint="Total across the whole day",value=daily)
            MinutesCard(title="At a time",hint="One sitting without a break",value=session)
            column(class="card") {
                text(class="section") {"Over the limit"}
                text(class="hint") {"Every cat loses love, food, and play each minute, and won't play or be petted. Afterwards they sulk for half as long, up to 15 minutes. Good apps wear that down."}
            }
        }
        Button(on:click=move |_| {
            let (daily, session) = (daily.get_untracked(), session.get_untracked());
            limits_command(limits, message, save_command(&package, goal, daily, session));
            editing.set(None);
        }) {"Save"}
        Button(variant=ButtonVariant::Ghost,on:click=move |_| {
            removed.set(limits.with_untracked(|l| l.apps.iter().find(|app| app.package == remove).cloned()));
            limits_command(limits, message, serde_json::json!({"op": "remove", "package": remove}));
            editing.set(None);
        }) {{if goal {"Remove good app"} else {"Remove limit"}}}
        WeekCard(limits=limits,package=Some(history),title="This week",hint="Minutes in this app")
    }
}

#[cfg(target_os = "android")]
#[component]
fn BedtimeCard(
    limits: RwSignal<LimitsState, LocalStorage>,
    message: RwSignal<String, LocalStorage>,
) -> impl IntoView {
    let send = move |on: bool, start: u32, end: u32| {
        limits_command(
            limits,
            message,
            serde_json::json!({"op": "bedtime", "on": on, "start": start % 24, "end": end % 24}),
        );
    };
    let now = move || limits.with_untracked(|l| (l.bedtime, l.bed_start, l.bed_end));
    let shift_start = move |by: u32| {
        let (on, start, end) = now();
        send(on, start + by, end)
    };
    let shift_end = move |by: u32| {
        let (on, start, end) = now();
        send(on, start, end + by)
    };
    let part = move |index: usize| {
        let parts = move || limits.with(|l| day_parts(l.bed_start, l.bed_end))[index];
        view! {
            box(class:hours-night=move ||parts().1,class:hours-day=move ||!parts().1,style=Signal::derive_local(move ||Some(format!("width: {:.2}%;",parts().0)))) {}
        }
    };
    view! {
        column(class="card") {
            row(class="toggle-row") {
                column(class="grow") {
                    text(class="section") {"Bedtime"}
                    text(class="hint") {"Any limited app counts as over its limit"}
                }
                Switch(a11y:label="Bedtime",checked=Binding::controlled(Signal::derive_local(move ||limits.with(|l| l.bedtime)), move |on: bool| { let (_, start, end) = now(); send(on, start, end) }))
            }
            if move ||limits.with(|l| l.bedtime) {
                row(class="hours") {{part(0)} {part(1)} {part(2)}}
                text(class="hint") {"From"}
                Stepper(value=Signal::derive_local(move ||limits.with(|l| format!("{}:00", l.bed_start))),name="Bedtime starts",on_less=Rc::new(move ||shift_start(23)),on_more=Rc::new(move ||shift_start(1)))
                text(class="hint") {"Until"}
                Stepper(value=Signal::derive_local(move ||limits.with(|l| format!("{}:00", l.bed_end))),name="Bedtime ends",on_less=Rc::new(move ||shift_end(23)),on_more=Rc::new(move ||shift_end(1)))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn limits(json: serde_json::Value) -> LimitsState {
        serde_json::from_value(json).unwrap()
    }

    #[test]
    fn headline_names_the_limit_that_runs_out_first() {
        let app = |label: &str, daily, used, goal| serde_json::json!({"package": label, "label": label, "session": 20, "daily": daily, "used": used, "goal": goal});
        let all = |apps: Vec<serde_json::Value>, bed: bool| {
            limits(
                serde_json::json!({"enabled": true, "access": true, "bedNow": bed, "bedEnd": 7, "apps": apps}),
            )
        };
        let title = |l: &LimitsState| headline(l).0;
        assert_eq!(title(&LimitsState::default()), "Tracking is off");
        assert_eq!(
            title(&all(vec![app("Duolingo", 20, 19, true)], false)),
            "No limits yet"
        );
        let two = vec![
            app("YouTube", 45, 12, false),
            app("Instagram", 60, 47, false),
        ];
        assert_eq!(
            title(&all(two.clone(), false)),
            "13 minutes of Instagram left"
        );
        assert_eq!(title(&all(two, true)), "It's bedtime");
        assert_eq!(
            title(&all(vec![app("Instagram", 60, 59, false)], false)),
            "1 minute of Instagram left"
        );
        assert_eq!(
            title(&all(vec![app("Instagram", 60, 75, false)], false)),
            "Instagram is used up today"
        );
        assert!(
            headline(&all(vec![app("Instagram", 60, 0, false)], false))
                .1
                .contains("20 minutes in one sitting")
        );
    }

    #[test]
    fn week_lines_up_days_and_marks_good_ones() {
        // 20,810 is Wednesday 23 December 2026.
        let l = limits(serde_json::json!({"over_ms": 0, "today": 20_810,
            "apps": [{"package": "a", "label": "A", "session": 20, "daily": 60, "used": 10}, {"package": "g", "label": "G", "session": 20, "daily": 20, "used": 5, "goal": true}],
            "history": [{"day": 20_803, "apps": {"a": 99}}, {"day": 20_808, "good": false, "apps": {"a": 70, "g": 9}}, {"day": 20_809, "good": true, "apps": {"a": 30, "g": 1}}]}));
        let all = week(&l, l.today, None);
        assert_eq!(
            all.iter().map(|day| day.letter).collect::<String>(),
            "TFSSMTW"
        );
        assert_eq!(
            all.iter().map(|day| day.minutes).collect::<Vec<_>>(),
            [None, None, None, None, Some(70), Some(30), Some(10)]
        );
        assert_eq!(
            all.iter().map(|day| day.good).collect::<Vec<_>>()[4..],
            [Some(false), Some(true), Some(true)]
        );
        assert_eq!(average(&all), Some(50));
        assert_eq!(week(&l, l.today, Some("g"))[6].minutes, Some(5));
        assert_eq!(average(&week(&LimitsState::default(), 20_810, None)), None);
    }

    #[test]
    fn steps_stay_in_range_and_undo_each_other() {
        assert_eq!(
            (less(5), more(1440), more(55), more(60), less(75), less(60)),
            (5, 1440, 60, 75, 60, 55)
        );
    }

    #[test]
    fn bedtime_bar_covers_one_day() {
        for (start, end) in [(22, 7), (1, 8), (0, 0), (7, 7)] {
            assert!(
                (day_parts(start, end).iter().map(|part| part.0).sum::<f32>() - 100.0).abs() < 0.01
            );
        }
        assert_eq!(day_parts(22, 7).map(|part| part.1), [true, false, true]);
        assert_eq!(day_parts(1, 8).map(|part| part.1), [false, true, false]);
    }
}
