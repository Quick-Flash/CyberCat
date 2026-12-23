//! The cats and everything they collect: list, one cat with its scrapbook, box finds, phone streak.

use crate::*;
use std::rc::Rc;

const FIND_NAMES: [&str; 24] = [
    "Mouse",
    "Yarn",
    "Sock",
    "Bell",
    "Spring",
    "Cork",
    "Paper",
    "Ribbon",
    "Leaf",
    "Shell",
    "Acorn",
    "Flower",
    "Pebble",
    "Pine cone",
    "Button",
    "Key",
    "Marble",
    "Spool",
    "Stamp",
    "Spoon",
    "Crown",
    "Globe",
    "Star",
    "Goldie",
];
const RARE_FIRST: usize = 20;
const TOY_LOVES: [&str; 8] = [
    "toy mice",
    "yarn",
    "odd socks",
    "bells",
    "springs",
    "corks",
    "paper balls",
    "ribbons",
];
const TRICK_DAYS: u32 = 30;
/// Same coins as the board pays, for streak days 1 to 14.
const STREAK_COINS: [u32; 14] = [2, 4, 5, 6, 7, 7, 8, 8, 8, 9, 9, 9, 9, 10];
#[cfg(target_os = "android")]
const BAD_DAY_DROP: u32 = 5;

/// Pictures as the board draws them, each also as a grey shape.
#[derive(Clone, Default)]
pub struct Art(pub Rc<Vec<[ImageBytes; 2]>>);

impl Art {
    pub fn finds() -> Self {
        Self::load(include_bytes!("finds.png"), FIND_NAMES.len())
    }

    pub fn shop() -> Self {
        Self::load(include_bytes!("shop.png"), shop::ITEMS)
    }

    fn load(sheet: &[u8], count: usize) -> Self {
        const SCALE: u32 = 4;
        let sheet = image::load_from_memory(sheet).expect("artwork").to_rgba8();
        let side = sheet.height();
        let png = |index: u32, grey: bool| {
            let picture = image::RgbaImage::from_fn(side * SCALE, side * SCALE, |x, y| {
                let pixel = *sheet.get_pixel(index * side + x / SCALE, y / SCALE);
                if grey {
                    image::Rgba([170, 158, 172, pixel[3]])
                } else {
                    pixel
                }
            });
            let mut bytes = std::io::Cursor::new(Vec::new());
            image::DynamicImage::ImageRgba8(picture)
                .write_to(&mut bytes, image::ImageFormat::Png)
                .expect("artwork");
            ImageBytes::new(bytes.into_inner())
        };
        Self(Rc::new(
            (0..count as u32)
                .map(|index| [png(index, false), png(index, true)])
                .collect(),
        ))
    }
}

/// A portrait kept for the scrapbook. `grown` names the stage a cat had just reached; without it the
/// picture belongs to that day's birthday or arrival.
#[derive(Clone)]
pub struct Snapshot {
    cat: u32,
    day: u32,
    grown: Option<String>,
    picture: ImageBytes,
}

/// How long after a party its picture may still be taken: until the app is next open.
const PARTY_DAYS: u32 = 7;

/// "id-day" or "id-day-stage".
fn snapshot_name(cat: u32, day: u32, grown: Option<&str>) -> String {
    grown.map_or_else(
        || format!("{cat}-{day}"),
        |stage| format!("{cat}-{day}-{stage}"),
    )
}

fn parse_snapshot_name(name: &str) -> Option<(u32, u32, Option<String>)> {
    let mut parts = name.splitn(3, '-');
    Some((
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
        parts.next().map(str::to_owned),
    ))
}

pub fn load_snapshots(dir: &std::path::Path) -> Vec<Snapshot> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    entries
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            let (cat, day, grown) = parse_snapshot_name(path.file_stem()?.to_str()?)?;
            Some(Snapshot {
                cat,
                day,
                grown,
                picture: ImageBytes::new(std::fs::read(&path).ok()?),
            })
        })
        .collect()
}

fn keep(state: &State, id: u32, day: u32, grown: Option<&str>, png: &[u8]) {
    let Some(dir) = &state.snapshot_dir else {
        return;
    };
    let _ = std::fs::create_dir_all(dir);
    if std::fs::write(
        dir.join(format!("{}.png", snapshot_name(id, day, grown))),
        png,
    )
    .is_ok()
    {
        state.snapshots.update(|all| {
            all.push(Snapshot {
                cat: id,
                day,
                grown: grown.map(str::to_owned),
                picture: ImageBytes::new(png.to_vec()),
            })
        });
    }
}

/// The first portrait after a cat grew up.
pub fn keep_portrait(state: &State, id: u32, day: u32, stage: &str, png: &[u8]) {
    keep(state, id, day, Some(stage), png);
}

/// The current portrait, for a birthday or arrival in the last week that has no picture yet.
pub fn keep_party_portrait(state: &State, cat: &Cat, id: u32, today: u32) {
    let Some((day, ..)) = scrapbook(cat, today)
        .into_iter()
        .next()
        .filter(|moment| today - moment.0 < PARTY_DAYS)
    else {
        return;
    };
    if state.snapshots.with_untracked(|all| {
        all.iter()
            .any(|one| one.cat == id && one.day == day && one.grown.is_none())
    }) {
        return;
    }
    if let Some(png) = state
        .portrait_dir
        .as_ref()
        .and_then(|dir| std::fs::read(dir.join(format!("{id}.png"))).ok())
    {
        keep(state, id, day, None, &png);
    }
}

/// The stage a portrait's key was made with. The key ends stage/coat/body/ears/belly/outfits/face.
pub fn stage_in_key(key: &str) -> Option<&str> {
    key.rsplit('/')
        .nth(6)
        .filter(|stage| ["kitten", "young", "adult"].contains(stage))
}

/// Seconds until the cats forgive, counted on from the last status.
pub fn sulk_left(status: &Status, age: Duration) -> u32 {
    status.sulk.saturating_sub(age.as_secs() as u32)
}

/// How the cats take today's phone use, when they sulk.
pub fn sulk_line(
    status: RwSignal<Option<Status>, LocalStorage>,
    last_update: RwSignal<Option<Instant>, LocalStorage>,
    now: Instant,
) -> Option<String> {
    let age = last_update
        .get()
        .map_or(Duration::MAX, |at| now.saturating_duration_since(at));
    status.with(|status| {
        let status = status.as_ref()?;
        if status.agitated == Some(true) {
            return Some("Sulking until you put the phone down".to_owned());
        }
        let left = sulk_left(status, age);
        (left > 0).then(|| format!("Sulking for {}:{:02} more", left / 60, left % 60))
    })
}

fn civil(day: u32) -> (i32, u32, u32) {
    let z = day + 719_468;
    let era = z / 146_097;
    let doe = z % 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    (
        (yoe + era * 400) as i32 + i32::from(month <= 2),
        month,
        doy - (153 * mp + 2) / 5 + 1,
    )
}

fn date(day: u32) -> String {
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let (_, month, date) = civil(day);
    format!("{date} {}", MONTHS[month as usize - 1])
}

/// The day a yearly date comes round for the `years`th time. 29 February waits for 1 March.
fn anniversary(from: u32, years: u32) -> u32 {
    let (year, month, date) = civil(from);
    let target = (year + years as i32, month, date);
    let mut day = from + years * 365;
    while civil(day) < target {
        day += 1;
    }
    day
}

fn plural(count: u32, one: &str) -> String {
    if count == 1 {
        format!("1 {one}")
    } else {
        format!("{count} {one}s")
    }
}

/// Moments so far, newest first: (day, title, note).
fn scrapbook(cat: &Cat, today: u32) -> Vec<(u32, String, String)> {
    if cat.met == 0 || today == 0 {
        return Vec::new();
    }
    let mut moments = vec![(
        cat.met,
        format!("{} came home", cat.name),
        cat.coat.clone().unwrap_or_default().replace('-', " "),
    )];
    for (age, title) in [(30, "One month old"), (182, "Half a year old")] {
        moments.push((cat.born + age, title.into(), "A party on CyberCat".into()));
    }
    for years in 1..40 {
        moments.push((
            anniversary(cat.born, years),
            format!("{} old", plural(years, "year")),
            "A party on CyberCat".into(),
        ));
        if cat.met != cat.born {
            moments.push((
                anniversary(cat.met, years),
                format!("{} together", plural(years, "year")),
                "Since the day you met".into(),
            ));
        }
    }
    moments.retain(|moment| moment.0 <= today);
    moments.sort_by_key(|moment| std::cmp::Reverse(moment.0));
    moments
}

/// The next birthday and how many days away it is.
fn next_birthday(cat: &Cat, today: u32) -> Option<(String, u32)> {
    if cat.born == 0 || today == 0 {
        return None;
    }
    let early = [
        (cat.born + 30, "One month".to_owned()),
        (cat.born + 182, "Half a year".to_owned()),
    ];
    early
        .into_iter()
        .chain((1..60).map(|years| (anniversary(cat.born, years), format!("Turns {years}"))))
        .find(|(day, _)| *day > today)
        .map(|(day, title)| (format!("{title} on {}", date(day)), day - today))
}

/// The lowest need, with the word for a cat that runs short of it.
fn lowest(cat: &Cat) -> (StatKind, i32, &'static str) {
    [
        (StatKind::Food, cat.food, "Hungry"),
        (StatKind::Play, cat.play, "Bored"),
        (StatKind::Energy, cat.energy, "Tired"),
        (StatKind::Health, cat.health, "Unwell"),
        (StatKind::Love, i32::from(cat.love.unwrap_or(100)), "Lonely"),
    ]
    .into_iter()
    .min_by_key(|need| need.1)
    .expect("five needs")
}

/// Word for how a cat is, and whether it needs someone.
fn mood(cat: &Cat) -> (&'static str, bool) {
    let (_, value, word) = lowest(cat);
    if cat.needs_vet {
        ("Needs the vet", true)
    } else if cat.sick {
        ("Sick", true)
    } else if value <= design::LOW_ABOVE {
        (word, true)
    } else if cat.sleeping {
        ("Asleep", false)
    } else {
        ("Happy", false)
    }
}

/// What to do about it on the board.
fn advice(cat: &Cat) -> Option<String> {
    let name = &cat.name;
    if cat.needs_vet {
        return Some(format!(
            "{name} needs the vet. Tap Check on CyberCat and book a visit."
        ));
    }
    if cat.sick {
        let illness = [
            "is sick",
            "has a cold",
            "has a tummy ache",
            "has a sore paw",
        ][usize::from(cat.illness).min(3)];
        return Some(format!(
            "{name} {illness}. On CyberCat, medicine takes two doses. Rest is free but takes four days."
        ));
    }
    let (kind, value, _) = lowest(cat);
    (value <= design::LOW_ABOVE).then(|| match kind {
        StatKind::Food => format!("Give {name} a meal. Tap Feed on CyberCat. It costs 5 coins."),
        StatKind::Play => format!("Play with {name}, or give them a box toy."),
        StatKind::Energy => format!("Let {name} nap. Tap Sleep on CyberCat."),
        StatKind::Health => "Keep food, play and energy up and health comes back.".to_owned(),
        StatKind::Love => format!("Pet or brush {name}, and grant a wish."),
    })
}

fn look(cat: &Cat) -> String {
    let mut words = vec![cat.stage.clone()];
    if let Some(coat) = &cat.coat {
        words.push(coat.replace('-', " "));
    }
    let mut line = words.join(" ");
    if let Some(first) = line.get(..1).map(str::to_uppercase) {
        line.replace_range(..1, &first);
    }
    if !cat.outfits.is_empty() {
        line.push_str(&format!(", wearing {}", cat.outfits.join(", ")));
    }
    line
}

#[derive(Clone, Copy, PartialEq)]
pub enum Page {
    List,
    Cat(usize),
    Finds,
    Shop,
}

#[component]
pub fn Cats(
    tick: RwSignal<Instant, LocalStorage>,
    tab: RwSignal<u8, LocalStorage>,
) -> impl IntoView {
    let page = RwSignal::new_local(Page::List);
    view! {
        if move ||page.get() == Page::List {
            scroll(class="page") {column(class="screen") {CatList(tick=tick,tab=tab,page=page)}}
        } else { if move ||page.get() == Page::Finds {
            scroll(class="page") {column(class="screen") {Finds(page=page)}}
        } else { if move ||page.get() == Page::Shop {
            scroll(class="page") {column(class="screen") {shop::Shop(page=page)}}
        } else {
            scroll(class="page") {column(class="screen") {OneCat(page=page)}}
        } } }
    }
}

#[component]
fn CatList(
    tick: RwSignal<Instant, LocalStorage>,
    tab: RwSignal<u8, LocalStorage>,
    page: RwSignal<Page, LocalStorage>,
) -> impl IntoView {
    let state = use_local_context::<State>().expect("app state");
    let (status, link, last_update, message) =
        (state.status, state.link, state.last_update, state.message);
    let has_status = move || status.with(Option::is_some);
    let entries = move || {
        status.with(|value| {
            value.as_ref().map_or_else(Vec::new, |s| {
                s.cats
                    .iter()
                    .enumerate()
                    .map(|(index, cat)| (cat.id.unwrap_or(index as u32), index))
                    .collect::<Vec<_>>()
            })
        })
    };
    let sulking = Memo::new(move |_| sulk_line(status, last_update, tick.get()));
    let title = move || {
        status.with(|s| {
            let Some(s) = s else { return "Cats".to_owned() };
            match s.cats.iter().find(|cat| mood(cat).1) {
                Some(cat) if mood(cat).0 == "Needs the vet" => {
                    format!("{} needs the vet", cat.name)
                }
                Some(cat) => format!("{} is {}", cat.name, mood(cat).0.to_lowercase()),
                None if sulking.with(Option::is_some) => "Sulking".to_owned(),
                None if s.cats.len() == 1 => format!("{} is fine", s.cats[0].name),
                None => "Everyone is fine".to_owned(),
            }
        })
    };
    let connection = move || {
        let now = tick.get();
        match last_update
            .get()
            .map(|at| now.saturating_duration_since(at).as_secs())
        {
            Some(age) => format!("{}, checked {age} s ago", link.get()),
            None => link.get(),
        }
    };
    let found = move || status.with(|s| s.as_ref().map_or(0, |s| s.finds.count_ones()));
    view! {
        text(class="title") {{title}}
        text(class="connection") {{connection}}
        if move ||!message.with(String::is_empty) {
            text(class="message") {{move ||message.get()}}
        }
        if move ||sulking.with(Option::is_some) {
            text(class="callout") {{move ||format!("Too much phone. {}.", sulking.get().unwrap_or_default())}}
        }
        if move ||!has_status() {
            column(class="card empty") {
                text(class="name") {"No CyberCat yet"}
                text(class="hint") {"Set one up from Setup. Your phone joins its setup Wi‑Fi, gives it your home Wi‑Fi, and pairs over Bluetooth."}
                Button(on:click=move |_|tab.set(2)) {"Set up CyberCat"}
            }
        }
        for entry in move ||entries(), key=|entry: &(u32,usize)|entry.0 {
            CatRow(status=status,portraits=state.portraits,index=entry.1,page=page,sulking=sulking)
        }
        if move ||has_status() {
            column(class="card") {
                row(class="toggle-row") {
                    column(class="grow") {
                        text(class="section") {"Shop"}
                        text(class="hint") {{move ||status.with(|s| shop::coins_line(s.as_ref()))}}
                    }
                    Button(variant=ButtonVariant::Secondary,class="fit",on:click=move |_|page.set(Page::Shop)) {"Look around"}
                }
            }
            column(class="card") {
                row(class="toggle-row") {
                    column(class="grow") {
                        text(class="section") {"Box finds"}
                        text(class="hint") {{move ||format!("{} of {} found", found(), FIND_NAMES.len())}}
                    }
                    Button(variant=ButtonVariant::Secondary,class="fit",on:click=move |_|page.set(Page::Finds)) {"See all"}
                }
            }
        }
    }
}

#[component]
pub fn Portrait(
    status: RwSignal<Option<Status>, LocalStorage>,
    portraits: RwSignal<HashMap<u32, (String, ImageBytes)>, LocalStorage>,
    index: usize,
    small: bool,
) -> impl IntoView {
    let source = move || {
        let id = status
            .with(|s| s.as_ref()?.cats.get(index)?.id)
            .unwrap_or(index as u32);
        portraits.with(|images| images.get(&id).map(|(_, image)| image.url()))
    };
    let (picture, empty) = if small {
        ("portrait-small", "portrait-small")
    } else {
        ("portrait-pixels", "portrait-empty")
    };
    view! {
        if move ||source().is_some() {
            {zgui::elements::image().class(picture).src(Signal::derive_local(source)).alt(Some("Cat portrait".to_string())).into_view()}
        } else {
            box(class=empty) {}
        }
    }
}

#[component]
fn CatRow(
    status: RwSignal<Option<Status>, LocalStorage>,
    portraits: RwSignal<HashMap<u32, (String, ImageBytes)>, LocalStorage>,
    index: usize,
    page: RwSignal<Page, LocalStorage>,
    sulking: Memo<Option<String>>,
) -> impl IntoView {
    let cat = move || status.with(|state| state.as_ref()?.cats.get(index).cloned());
    let need = Memo::new(move |_| cat().map_or(StatKind::Food, |cat| lowest(&cat).0));
    let urgent = move || cat().is_some_and(|cat| mood(&cat).1);
    let word = move || {
        cat().map_or("", |cat| match mood(&cat).0 {
            "Happy" if sulking.with(Option::is_some) => "Sulking",
            word => word,
        })
    };
    view! {
        row(class="card cat-row",a11y:role=Role::Button,a11y:label=move ||format!("About {}", cat().map(|cat|cat.name).unwrap_or_default()),on:click=move |_|page.set(Page::Cat(index))) {
            Portrait(status=status,portraits=portraits,index=index,small=true)
            column(class="grow cat-row-text") {
                row(class="toggle-row") {
                    text(class="cat-name grow") {{move ||cat().map(|cat|cat.name).unwrap_or_default()}}
                    text(class="tag",class:tag-alert=urgent) {{word}}
                }
                {move ||{ let kind = need.get(); view! { Meter(status=status,index=index,kind=kind) } }}
            }
        }
    }
}

#[component]
fn OneCat(page: RwSignal<Page, LocalStorage>) -> impl IntoView {
    let state = use_local_context::<State>().expect("app state");
    let status = state.status;
    let Page::Cat(index) = page.get_untracked() else {
        unreachable!("only shown for a cat")
    };
    let cat = move || status.with(|state| state.as_ref()?.cats.get(index).cloned());
    let today = move || status.with(|s| s.as_ref().map_or(0, |s| s.day));
    let line = move |make: fn(&Cat) -> String| cat().map(|cat| make(&cat)).unwrap_or_default();
    let trick = move || {
        cat()
            .map(|cat| match cat.trick {
                1 => "Knows: high five".to_owned(),
                2 => "Knows: backflip".to_owned(),
                _ if cat.together >= TRICK_DAYS => "Ready to learn a trick on CyberCat".to_owned(),
                _ => format!("Learns a trick after {}", plural(TRICK_DAYS, "day")),
            })
            .unwrap_or_default()
    };
    let birthday = move || cat().and_then(|cat| next_birthday(&cat, today()));
    let id = move || cat().and_then(|cat| cat.id).unwrap_or(index as u32);
    let snapshots = state.snapshots;
    let moments = move || {
        let mut moments = cat()
            .map(|cat| scrapbook(&cat, today()))
            .unwrap_or_default();
        snapshots.with(|all| {
            for one in all.iter().filter(|one| one.cat == id()) {
                if let Some(stage) = &one.grown {
                    moments.push((
                        one.day,
                        if stage == "adult" {
                            "Grew up".to_owned()
                        } else {
                            "Not a kitten any more".to_owned()
                        },
                        format!(
                            "First day as {}",
                            if stage == "adult" {
                                "an adult"
                            } else {
                                "a young cat"
                            }
                        ),
                    ));
                }
            }
        });
        moments.sort_by_key(|moment| std::cmp::Reverse(moment.0));
        moments
    };
    let picture = move |moment: &(u32, String, String)| {
        let grown = moment.2.starts_with("First day as");
        snapshots.with(|all| {
            all.iter()
                .find(|one| one.cat == id() && one.day == moment.0 && one.grown.is_some() == grown)
                .map(|one| one.picture.url())
        })
    };
    view! {
        row(class="toggle-row") {
            Button(variant=ButtonVariant::Secondary,class="fit",on:click=move |_|page.set(Page::List)) {"‹ Cats"}
        }
        Portrait(status=status,portraits=state.portraits,index=index,small=false)
        text(class="title") {{move ||line(|cat|cat.name.clone())}}
        text(class="connection") {{move ||line(look)}}
        if move ||cat().and_then(|cat|advice(&cat)).is_some() {
            text(class="callout") {{move ||cat().and_then(|cat|advice(&cat)).unwrap_or_default()}}
        }
        if move ||cat().is_some_and(|cat|cat.wish.is_some()) {
            column(class="card wish") {
                text(class="section") {{move ||cat().and_then(|cat|cat.wish).unwrap_or_default()}}
                text(class="hint") {"A gold wish, waiting on CyberCat until bedtime"}
            }
        }
        column(class="card") {
            Meter(status=status,index=index,kind=StatKind::Food)
            Meter(status=status,index=index,kind=StatKind::Play)
            Meter(status=status,index=index,kind=StatKind::Energy)
            Meter(status=status,index=index,kind=StatKind::Love)
            Meter(status=status,index=index,kind=StatKind::Health)
        }
        row(class="pair") {
            column(class="card") {
                text(class="hint") {"Time together"}
                text(class="name") {{move ||cat().map(|cat|plural(cat.together, "day")).unwrap_or_default()}}
                text(class="hint") {{trick}}
            }
            column(class="card") {
                text(class="hint") {"Next birthday"}
                text(class="name") {{move ||birthday().map_or("?".to_owned(), |(_, days)|format!("In {}", plural(days, "day")))}}
                text(class="hint") {{move ||birthday().map_or("Once the clock is set".to_owned(), |(title, _)|title)}}
            }
        }
        column(class="card") {
            text(class="section") {"Favourite toy"}
            text(class="hint") {{move ||cat().map(|cat|match cat.favourite.and_then(|toy|TOY_LOVES.get(toy)) {
                Some(toy) => format!("{} loves {toy}", cat.name),
                None => "Not known yet. Give box toys on CyberCat to find out.".to_owned(),
            }).unwrap_or_default()}}
        }
        if move ||!moments().is_empty() {
            text(class="section") {"Scrapbook"}
            column(class="card") {
                for moment in move ||moments().into_iter().map(|moment| { let url = picture(&moment); (moment, url) }).collect::<Vec<_>>(), key=|entry: &((u32,String,String),Option<_>)|(entry.0.clone(), entry.1.is_some()) {
                    row(class="moment") {
                        text(class="moment-date") {{date(moment.0.0)}}
                        column(class="grow") {
                            text(class="moment-title") {{moment.0.1}}
                            text(class="hint") {{moment.0.2}}
                        }
                        {moment.1.map(|url| zgui::elements::image().class("moment-picture").src(url).alt(Some("Portrait from that day".to_string())).into_view())}
                    }
                }
            }
        }
    }
}

#[component]
fn Finds(page: RwSignal<Page, LocalStorage>) -> impl IntoView {
    let state = use_local_context::<State>().expect("app state");
    let status = state.status;
    let art = state.finds.clone();
    let owned = Memo::new(move |_| status.with(|s| s.as_ref().map_or(0, |s| s.finds)));
    let tiles = move |range: std::ops::Range<usize>| {
        range
            .map(|index| (index, owned.get() >> index & 1 != 0))
            .collect::<Vec<_>>()
    };
    let rare_art = art.clone();
    view! {
        row(class="toggle-row") {
            Button(variant=ButtonVariant::Secondary,class="fit",on:click=move |_|page.set(Page::List)) {"‹ Cats"}
        }
        text(class="title") {"Box finds"}
        text(class="connection") {{move ||format!("{} of {} found. One free box a day on CyberCat.", owned.get().count_ones(), FIND_NAMES.len())}}
        column(class="card") {
            text(class="section") {"What a box can hold"}
            text(class="hint") {"50%  Coins or a free meal"}
            text(class="hint") {"35%  Everyday find"}
            text(class="hint") {"10%  A hiding friend"}
            text(class="hint") {"5%  Rare find"}
        }
        text(class="section") {"Everyday finds"}
        row(class="finds") {
            for tile in move ||tiles(0..RARE_FIRST), key=|tile: &(usize,bool)|*tile {
                FindTile(art=art.clone(),index=tile.0,owned=tile.1)
            }
        }
        text(class="section") {"Rare finds"}
        row(class="finds") {
            for tile in move ||tiles(RARE_FIRST..FIND_NAMES.len()), key=|tile: &(usize,bool)|*tile {
                FindTile(art=rare_art.clone(),index=tile.0,owned=tile.1)
            }
        }
    }
}

/// Missing everyday finds stay a surprise; missing rares show their shape.
#[component]
fn FindTile(art: Art, index: usize, owned: bool) -> impl IntoView {
    let rare = index >= RARE_FIRST;
    let name = if owned {
        FIND_NAMES[index]
    } else if rare {
        "Rare"
    } else {
        "Not found"
    };
    let shown = owned || rare;
    let url = art.0[index][usize::from(!owned)].url();
    view! {
        column(class="find",class:find-missing=move ||!owned,class:find-rare=move ||rare) {
            if move ||shown {
                {zgui::elements::image().class("find-art").src(url.clone()).alt(Some(name.to_string())).into_view()}
            } else {
                text(class="find-unknown") {"?"}
            }
            text(class="find-name") {{name}}
        }
    }
}

/// Good phone days, and how today is going.
#[cfg(target_os = "android")]
#[component]
pub fn StreakCard(limits: RwSignal<LimitsState, LocalStorage>) -> impl IntoView {
    let status = use_local_context::<State>().expect("app state").status;
    let streak = move || status.with(|s| s.as_ref().map_or(0, |s| s.streak));
    let coins = |day: u32| STREAK_COINS[(day.max(1) as usize).min(STREAK_COINS.len()) - 1];
    let limited = move || limits.with(|l| l.enabled && l.apps.iter().any(|app| !app.goal));
    let bad = move || limits.with(|l| l.over_ms >= 60_000);
    let today = move || {
        let streak = streak();
        if !limited() {
            "Add a limit and turn tracking on to start a streak.".to_owned()
        } else if bad() {
            let left = streak
                .min(STREAK_COINS.len() as u32)
                .saturating_sub(BAD_DAY_DROP);
            format!(
                "Today went over a limit. Tomorrow starts from day {left}, with no coins in the morning."
            )
        } else {
            format!(
                "Today is on track. Keep every limit for {} coins tomorrow.",
                coins(streak + 1)
            )
        }
    };
    let bars = STREAK_COINS.iter().enumerate().map(|(index, &coins)| {
        let day = index as u32 + 1;
        view! {
            column(class="stair") {
                text(class="stair-coins") {{coins.to_string()}}
                box(class="stair-bar",class:stair-done=move ||streak() >= day,style=format!("height: {}px;", coins * 6)) {}
            }
        }
    }).collect::<Vec<_>>();
    view! {
        column(class="deck") {
            text(class="deck-label") {"Good phone days"}
            text(class="deck-title") {{move ||match streak() { 0 => "Fresh start".to_owned(), day => format!("Day {day}") }}}
            text(class="deck-label") {{today}}
            row(class="stairs") {{bars}}
            row(class="toggle-row") {
                text(class="deck-label grow") {"Day 1"}
                text(class="deck-label") {"Day 14, then 10 a day"}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cat(born: u32, met: u32) -> Cat {
        serde_json::from_value(serde_json::json!({
            "name": "Miso", "stage": "adult", "coat": "seal-point", "food": 80, "play": 20, "energy": 70, "health": 90,
            "love": 60, "sleeping": false, "sick": false, "needsVet": false, "born": born, "met": met
        }))
        .unwrap()
    }

    #[test]
    fn dates_and_birthdays_follow_the_calendar() {
        assert_eq!(civil(20_810), (2026, 12, 23));
        assert_eq!(date(20_810), "23 Dec");
        assert_eq!(anniversary(20_810, 1), 20_810 + 365);
        assert_eq!(date(anniversary(19_782, 1)), "1 Mar"); // born 2024-02-29
        let cat = cat(20_810, 20_810);
        assert_eq!(
            next_birthday(&cat, 20_810),
            Some(("One month on 22 Jan".into(), 30))
        );
        assert_eq!(
            next_birthday(&cat, 20_810 + 182),
            Some(("Turns 1 on 23 Dec".into(), 183))
        );
        assert_eq!(next_birthday(&cat, 0), None);
    }

    #[test]
    fn scrapbook_lists_only_what_has_happened_newest_first() {
        let book = scrapbook(&cat(20_000, 20_014), 20_000 + 366);
        let titles: Vec<_> = book.iter().map(|moment| moment.1.as_str()).collect();
        assert_eq!(
            titles,
            [
                "1 year old",
                "Half a year old",
                "One month old",
                "Miso came home"
            ]
        );
    }

    #[test]
    fn snapshots_keep_their_cat_day_and_stage() {
        assert_eq!(
            parse_snapshot_name(&snapshot_name(7, 20_810, None)),
            Some((7, 20_810, None))
        );
        assert_eq!(
            parse_snapshot_name(&snapshot_name(7, 20_810, Some("adult"))),
            Some((7, 20_810, Some("adult".into())))
        );
        assert_eq!(parse_snapshot_name("notes"), None);
        let key = "http://10.0.0.2/0/kitten/Some(\"gray\")/None/None/None/[\"party hat\"]/false";
        assert_eq!(stage_in_key(key), Some("kitten"));
        assert_eq!(stage_in_key("other"), None);
    }

    #[test]
    fn mood_names_the_worst_need() {
        let mut cat = cat(0, 0);
        assert_eq!(mood(&cat), ("Bored", true));
        cat.play = 60;
        assert_eq!(mood(&cat), ("Happy", false));
        cat.sick = true;
        assert_eq!(mood(&cat), ("Sick", true));
        assert_eq!(look(&cat), "Adult seal point");
    }
}
