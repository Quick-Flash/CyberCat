//! Full-screen menus: settings, shop, rooms, items, naming, profile, shelter, stats, clinic.

use super::*;
use crate::pet::{self, RENAME_PRICE, ROOM_COLORS, SHELTER_COUNT};

fn title(g: &mut Gfx, text: &str) {
    deck::heading(g, "");
    deck::center(g, Font::SansBold12, pal::INK, text, W / 2, 18);
}

fn back_row(g: &mut Gfx, label: &str) {
    g.fill_round_rect(14, BACK_ROW_Y, W - 28, OPTION_ROW_H, 8, BUTTON);
    g.set_text_color(CREAM);
    g.draw_string(label, W / 2, BACK_ROW_Y + OPTION_ROW_H / 2);
}

fn test_button(g: &mut Gfx, x: i32, y: i32, width: i32, height: i32, label: &str, color: u16) {
    g.fill_round_rect(x, y, width, height, 5, color);
    g.set_text_color(CREAM);
    g.draw_string(label, x + width / 2, y + height / 2);
}

fn arrow_pair(g: &mut Gfx, y: i32, label: &str, left: &str, right: &str) {
    test_button(g, 14, y, 43, TEST_ROW_H, left, BUTTON);
    test_button(g, 183, y, 43, TEST_ROW_H, right, BUTTON);
    g.set_text_color(pal::INK);
    g.draw_string(label, W / 2, y + TEST_ROW_H / 2);
}

impl Ui<'_> {
    pub(super) fn draw_options(&mut self, message: Option<&str>) {
        let test = self.pet.test_mode();
        self.present(0, 320, |ui, g| {
            deck::heading(
                g,
                message.unwrap_or(if test { "Test settings" } else { "Setup" }),
            );
            let clock = if ui.clock_12_hour {
                "Clock format: AM/PM"
            } else {
                "Clock format: 24-hour"
            };
            let test_label = if test {
                "Test controls"
            } else {
                "Start test mode"
            };
            let reset = if test {
                "Discard test session"
            } else {
                "Reset everything"
            };
            let rows: [(&str, i32); 8] = [
                ("Get app", APP_ROW_Y),
                ("Set up Wi-Fi", WIFI_ROW_Y),
                ("Calibrate touch", CALIBRATE_ROW_Y),
                ("Backlight", BACKLIGHT_ROW_Y),
                (clock, CLOCK_FORMAT_ROW_Y),
                ("Care difficulty", CARE_ROW_Y),
                (test_label, TEST_ROW_Y),
                (reset, RESET_ROW_Y),
            ];
            g.set_font(Font::SansBold9);
            for (i, &(label, row)) in rows.iter().enumerate() {
                if i == 6 && !TEST_BUILD {
                    continue;
                }
                if test && (WIFI_ROW_Y..CARE_ROW_Y).contains(&row) {
                    continue;
                }
                let danger = row == RESET_ROW_Y;
                g.fill_round_rect(
                    8,
                    row,
                    W - 16,
                    SETTINGS_ROW_H,
                    8,
                    if danger {
                        rgb(226, 178, 188)
                    } else {
                        deck::TILE
                    },
                );
                deck::left(
                    g,
                    Font::SansBold9,
                    if danger { deck::WINE } else { pal::INK },
                    label,
                    20,
                    row + SETTINGS_ROW_H / 2,
                );
            }
            if test {
                deck::center(g, Font::Font2, pal::INK, "Temporary household", W / 2, 96);
                deck::center(
                    g,
                    Font::Font2,
                    pal::INK,
                    "Cat changes are never saved",
                    W / 2,
                    118,
                );
            }
            ui.page_nav(g, 3);
        });
    }

    pub(super) fn draw_app_download(&mut self) {
        // QR modules for https://github.com/Quick-Flash/CyberCat/releases, low error correction.
        const MODULES: [u32; 29] = [
            0x1fdd947f, 0x1056a541, 0x1740505d, 0x174bf75d, 0x175f025d, 0x10579b41, 0x1fd5557f,
            0x0011ce00, 0x0ab6fbdf, 0x11df54ac, 0x0110c5d4, 0x0a001882, 0x0610a751, 0x11f52b28,
            0x0733e66a, 0x09fcc0a7, 0x06ab75d5, 0x15ef4e05, 0x05d1a37d, 0x08741c15, 0x1dfae0d5,
            0x1f158d00, 0x075dc77f, 0x09195641, 0x0df2755d, 0x1618295d, 0x0ffec75d, 0x0ab08741,
            0x05ca777f,
        ];
        const SIZE: i32 = MODULES.len() as i32;
        const SCALE: i32 = 5;
        const QUIET: i32 = 4 * SCALE;
        const WIDTH: i32 = SIZE * SCALE + 2 * QUIET;
        const X: i32 = (W - WIDTH) / 2;
        const Y: i32 = 59;
        self.present(0, 320, |_, g| {
            g.fill_screen(BG);
            g.set_text_datum(Datum::MiddleCenter);
            g.set_font(Font::SansBold9);
            g.set_text_color(pal::INK);
            g.draw_string("Download CyberCat", W / 2, 24);
            g.fill_rect(X, Y, WIDTH, WIDTH, pal::WHITE);
            for (row, bits) in MODULES.iter().enumerate() {
                for col in 0..SIZE {
                    if bits & (1 << col) != 0 {
                        g.fill_rect(
                            X + QUIET + col * SCALE,
                            Y + QUIET + row as i32 * SCALE,
                            SCALE,
                            SCALE,
                            rgb(0, 0, 0),
                        );
                    }
                }
            }
            g.set_font(Font::Font2);
            g.draw_string("Scan and open cybercat.apk", W / 2, 255);
            g.fill_round_rect(14, BACK_ROW_Y, W - 28, SETTINGS_ROW_H, 8, BUTTON);
            g.set_text_color(CREAM);
            g.draw_string("Back", W / 2, BACK_ROW_Y + SETTINGS_ROW_H / 2);
        });
    }

    pub(super) fn draw_test(&mut self, message: Option<&str>) {
        self.present(0, 320, |ui, g| {
            let pet = &ui.pet;
            title(g, "Test mode");
            g.set_font(Font::Font2);
            let tabs = ["Stats", "Age/health", "Family"];
            let on = rgb(78, 119, 106);
            for i in 0..3 {
                test_button(
                    g,
                    BTN_X[i],
                    TEST_TAB_Y,
                    BTN_W,
                    TEST_ROW_H,
                    tabs[i],
                    if i == ui.test_tab as usize {
                        on
                    } else {
                        BUTTON
                    },
                );
            }
            let cat = pet.selected();
            let label = text!(38, "{} ({}/{})", pet.name(cat), cat + 1, pet.count());
            arrow_pair(g, TEST_CAT_Y, label.as_str(), "<", ">");
            if ui.test_tab == 0 {
                let st = pet.stats();
                let values = [
                    st.food / 10,
                    st.fun / 10,
                    st.energy / 10,
                    st.health / 10,
                    pet.affection() as i16,
                ];
                let names = ["Food", "Play", "Energy", "Health", "Love"];
                for i in 0..5 {
                    let label = text!(38, "{} {}%", names[i], values[i] as u16);
                    arrow_pair(
                        g,
                        TEST_FIRST_Y + i as i32 * TEST_ROW_GAP,
                        label.as_str(),
                        "-",
                        "+",
                    );
                }
            } else if ui.test_tab == 1 {
                let label = text!(38, "{} days old", pet.age_minutes() / 1440);
                arrow_pair(g, TEST_FIRST_Y, label.as_str(), "-1 day", "+1 day");
                let ages = ["Kitten", "Young", "Adult"];
                let health = ["Healthy", "Sick", "Needs vet"];
                let illness = if pet.needs_vet(cat) {
                    2
                } else if pet.sick(cat) {
                    1
                } else {
                    0
                };
                for i in 0..3 {
                    test_button(
                        g,
                        BTN_X[i],
                        TEST_FIRST_Y + TEST_ROW_GAP,
                        BTN_W,
                        TEST_ROW_H,
                        ages[i],
                        if i == pet.stage() as usize {
                            on
                        } else {
                            BUTTON
                        },
                    );
                    test_button(
                        g,
                        BTN_X[i],
                        TEST_FIRST_Y + 3 * TEST_ROW_GAP,
                        BTN_W,
                        TEST_ROW_H,
                        health[i],
                        if i == illness { on } else { BUTTON },
                    );
                }
            } else {
                if pet.count() > 1 {
                    arrow_pair(g, TEST_FIRST_Y, "", "<", ">");
                    g.set_font(Font::Font0);
                    g.draw_string(pet.name(ui.test_other), W / 2, TEST_FIRST_Y + 6);
                    let label = text!(
                        38,
                        "{}  {:+}",
                        pet.relationship_label(cat, ui.test_other),
                        pet.bond(cat, ui.test_other)
                    );
                    g.draw_string(label.as_str(), W / 2, TEST_FIRST_Y + 18);
                    g.set_font(Font::Font2);
                } else {
                    g.set_text_color(pal::INK);
                    g.draw_string(
                        "Add an adult to test relationships",
                        W / 2,
                        TEST_FIRST_Y + TEST_ROW_H / 2,
                    );
                }
                let actions = ["Friends", "Pair", "Have kitten"];
                for i in 0..3 {
                    test_button(
                        g,
                        BTN_X[i],
                        TEST_FIRST_Y + TEST_ROW_GAP,
                        BTN_W,
                        TEST_ROW_H,
                        actions[i],
                        if pet.count() > 1 {
                            BUTTON
                        } else {
                            rgb(138, 125, 140)
                        },
                    );
                }
                test_button(
                    g,
                    14,
                    TEST_FIRST_Y + 2 * TEST_ROW_GAP,
                    102,
                    TEST_ROW_H,
                    "Add female",
                    BUTTON,
                );
                test_button(
                    g,
                    124,
                    TEST_FIRST_Y + 2 * TEST_ROW_GAP,
                    102,
                    TEST_ROW_H,
                    "Add male",
                    BUTTON,
                );
            }
            g.set_text_color(pal::INK);
            g.set_font(Font::Font0);
            g.draw_string(
                message.unwrap_or("Unlimited coins. Temporary changes."),
                W / 2,
                251,
            );
            g.set_font(Font::Font2);
            test_button(g, 14, BACK_ROW_Y, 102, OPTION_ROW_H, "Back to room", BUTTON);
            test_button(
                g,
                124,
                BACK_ROW_Y,
                102,
                OPTION_ROW_H,
                "Discard & exit",
                rgb(151, 61, 77),
            );
        });
    }

    pub(super) fn press_test(&mut self, x: i32, y: i32) {
        let cat = self.pet.selected() as i32;
        let count = self.pet.count() as i32;
        let arrow = if (14..57).contains(&x) {
            -1
        } else if (183..226).contains(&x) {
            1
        } else {
            0
        };
        let mut column = -1;
        for (i, left) in BTN_X.into_iter().enumerate() {
            if (left..left + BTN_W).contains(&x) {
                column = i as i32;
            }
        }
        let mut message = None;
        if (BACK_ROW_Y..BACK_ROW_Y + OPTION_ROW_H).contains(&y) {
            if (124..226).contains(&x) {
                self.request = Request::Restart;
                return;
            }
            if (14..116).contains(&x) {
                self.enter_room(cat as u8, -1);
                self.mode = Mode::Play;
                self.redraw_all();
            }
            return;
        }
        if column >= 0 && (TEST_TAB_Y..TEST_TAB_Y + TEST_ROW_H).contains(&y) {
            self.test_tab = column as u8;
        } else if arrow != 0 && (TEST_CAT_Y..TEST_CAT_Y + TEST_ROW_H).contains(&y) {
            self.pet.select(((cat + count + arrow) % count) as u8);
        } else {
            if y < TEST_FIRST_Y || (y - TEST_FIRST_Y) % TEST_ROW_GAP >= TEST_ROW_H {
                return;
            }
            let row = (y - TEST_FIRST_Y) / TEST_ROW_GAP;
            let tab = self.test_tab;
            if tab == 0 && row < 5 && arrow != 0 {
                let stat = [
                    pet::TestStat::Food,
                    pet::TestStat::Fun,
                    pet::TestStat::Energy,
                    pet::TestStat::Health,
                    pet::TestStat::Love,
                ][row as usize];
                self.pet.change_test_stat(stat, arrow * 10);
            } else if tab == 1 && row == 0 && arrow != 0 {
                self.pet.change_test_age(arrow);
            } else if tab == 1 && row == 1 && column >= 0 {
                self.pet
                    .set_test_age([Stage::Kitten, Stage::Young, Stage::Adult][column as usize]);
            } else if tab == 1 && row == 3 && column >= 0 {
                self.pet.set_test_illness(column != 0, column == 2);
            } else if tab == 2 && row == 0 && count > 1 && arrow != 0 {
                loop {
                    self.test_other = ((self.test_other as i32 + count + arrow) % count) as u8;
                    if self.test_other as i32 != cat {
                        break;
                    }
                }
            } else if tab == 2 && row == 1 && column >= 0 {
                message = Some(if count > 1 {
                    let action = [
                        pet::TestRelationship::Friends,
                        pet::TestRelationship::Pair,
                        pet::TestRelationship::Kitten,
                    ][column as usize];
                    self.pet.test_relationship(self.test_other, action)
                } else {
                    "Add another cat first"
                });
            } else if tab == 2 && row == 2 && (14..226).contains(&x) && !(116..124).contains(&x) {
                if self.pet.add_test_cat(if x < 116 {
                    Gender::Female
                } else {
                    Gender::Male
                }) {
                    self.test_other = self.pet.count() - 1;
                    message = Some("Adult added. See Cats");
                } else {
                    message = Some("House full");
                }
            } else {
                return;
            }
        }
        if self.test_other >= self.pet.count() || self.test_other == self.pet.selected() {
            self.test_other = (self.pet.selected() + 1) % self.pet.count();
        }
        self.draw_test(message);
    }

    pub(super) fn draw_backlight(&mut self, full: bool, save_failed: bool) {
        let g = &mut self.lcd;
        g.set_text_datum(Datum::MiddleCenter);
        if full {
            title(g, "Backlight");
            g.set_text_color(CREAM);
            g.fill_round_rect(14, BACK_ROW_Y, W - 28, OPTION_ROW_H, 8, BUTTON);
            g.set_font(Font::SansBold9);
            g.draw_string("Save & Back", W / 2, BACK_ROW_Y + OPTION_ROW_H / 2);
        }
        let labels = [
            "Day brightness",
            "Night brightness",
            "Night starts",
            "Night ends",
        ];
        let b = self.backlight;
        let values = [b.day, b.night, b.start, b.end];
        g.set_font(Font::Font2);
        for i in 0..4 {
            let y = LIGHT_CONTROL_Y + i as i32 * LIGHT_CONTROL_GAP;
            g.fill_round_rect(
                14 + LIGHT_BUTTON_W + 4,
                y,
                W - 2 * (14 + LIGHT_BUTTON_W + 4),
                LIGHT_CONTROL_H,
                5,
                if self.backlight_preview == i as i8 {
                    rgb(176, 208, 176)
                } else {
                    deck::TILE
                },
            );
            g.set_text_color(pal::INK);
            g.draw_string(labels[i], W / 2, y + 9);
            let value = if i < 2 {
                text!(12, "{}%", values[i])
            } else {
                let (digits, period) =
                    format_clock(Some(values[i] as i32 * 30), self.clock_12_hour);
                text!(
                    12,
                    "{}{}{}",
                    digits.as_str(),
                    if period.is_empty() { "" } else { " " },
                    period
                )
            };
            g.draw_string(value.as_str(), W / 2, y + 25);
            if full {
                g.fill_round_rect(14, y, LIGHT_BUTTON_W, LIGHT_CONTROL_H, 5, BUTTON);
                g.fill_round_rect(
                    W - 14 - LIGHT_BUTTON_W,
                    y,
                    LIGHT_BUTTON_W,
                    LIGHT_CONTROL_H,
                    5,
                    BUTTON,
                );
                g.set_text_color(CREAM);
                g.draw_string("-", 14 + LIGHT_BUTTON_W / 2, y + LIGHT_CONTROL_H / 2);
                g.draw_string("+", W - 14 - LIGHT_BUTTON_W / 2, y + LIGHT_CONTROL_H / 2);
            }
        }
        let schedule_y = LIGHT_CONTROL_Y + 4 * LIGHT_CONTROL_GAP;
        let enabled = b.enabled != 0;
        g.fill_round_rect(
            14,
            schedule_y,
            W - 28,
            LIGHT_CONTROL_H,
            5,
            if enabled { rgb(78, 119, 106) } else { BUTTON },
        );
        g.set_text_color(CREAM);
        g.draw_string(
            if enabled {
                "Night schedule: On"
            } else {
                "Night schedule: Off"
            },
            W / 2,
            schedule_y + LIGHT_CONTROL_H / 2,
        );
        g.fill_rect(
            0,
            schedule_y + LIGHT_CONTROL_H,
            W,
            BACK_ROW_Y - schedule_y - LIGHT_CONTROL_H,
            BG,
        );
        g.set_text_color(pal::INK);
        if save_failed {
            g.draw_string("Could not save. Tap to retry.", W / 2, 258);
        } else if enabled && b.start == b.end {
            g.draw_string("Same times: no night hours", W / 2, 258);
        } else if enabled && self.backlight_local_minute < 0 {
            g.draw_string("Sync clock to use night hours", W / 2, 258);
        }
    }

    pub(super) fn draw_care(&mut self) {
        let (drain, gain) = (self.pet.care_drain(), self.pet.care_gain());
        self.present(0, 320, |_, g| {
            title(g, "Care difficulty");
            g.set_font(Font::Font2);
            for control in 0..2 {
                let y = 72 + control * 82;
                let selected = if control != 0 { gain } else { drain };
                g.set_text_color(pal::INK);
                g.draw_string(
                    if control != 0 {
                        "Recovery and gains"
                    } else {
                        "Stat drain and losses"
                    },
                    W / 2,
                    y,
                );
                for level in 0..pet::CARE_LEVELS {
                    let x = 10 + level as i32 * 44;
                    g.fill_round_rect(
                        x,
                        y + 15,
                        41,
                        36,
                        5,
                        if level == selected {
                            rgb(78, 119, 106)
                        } else {
                            BUTTON
                        },
                    );
                    g.set_text_color(CREAM);
                    let pct = if control != 0 {
                        Pet::gain_percent(level)
                    } else {
                        Pet::drain_percent(level)
                    };
                    g.draw_string(text!(6, "{}%", pct).as_str(), x + 20, y + 33);
                }
            }
            g.set_text_color(pal::INK);
            g.draw_string("Lower drain for easier care", W / 2, 232);
            back_row(g, "Back");
        });
    }

    pub(super) fn draw_paint(&mut self, message: Option<&str>) {
        let current = self.pet.room_color(self.room_cat) as usize;
        self.present(0, 320, |_, g| {
            title(g, "Room color");
            g.set_font(Font::Font2);
            for i in 0..ROOM_COLORS as usize {
                let x = 14 + (i % 2) as i32 * 112;
                let y = 65 + (i / 2) as i32 * 53;
                g.fill_round_rect(x, y, 100, 44, 8, ROOM_PAINTS[i]);
                if i == current {
                    for inset in 0..3 {
                        g.draw_round_rect(
                            x - 3 + inset,
                            y - 3 + inset,
                            106 - 2 * inset,
                            50 - 2 * inset,
                            10 - inset,
                            deck::GOLD,
                        );
                    }
                }
                g.set_text_color(pal::INK);
                g.draw_string(PAINT_NAMES[i], x + 50, y + 22);
            }
            g.set_text_color(pal::INK);
            if let Some(message) = message {
                g.draw_string(message, W / 2, 242);
            }
            back_row(g, "Back");
        });
    }

    pub(super) fn shows_decor(&self, item: Decor) -> bool {
        (self.mode == Mode::PlaceDecor && self.placing_decor == item)
            || self.pet.decor_placed(self.room_cat, item)
    }

    pub(super) fn decor_x(&self, item: Decor) -> i32 {
        if self.mode == Mode::PlaceDecor && self.placing_decor == item {
            self.decor_preview_x
        } else {
            self.pet.decor_position(self.room_cat, item) as i32
        }
    }

    pub(super) fn draw_placement(&mut self, message: Option<&str>) {
        let item = self.placing_decor;
        let owned = self.pet.owns_decor(self.room_cat, item);
        let removable = self.pet.decor_placed(self.room_cat, item);
        let g = &mut self.lcd;
        g.fill_rect(0, STAGE_Y + STAGE_H, W, 320 - STAGE_Y - STAGE_H, BG);
        deck::center(
            g,
            Font::SansBold12,
            pal::INK,
            DECOR_ITEMS[item as usize],
            W / 2,
            224,
        );
        deck::center(
            g,
            Font::Font2,
            pal::INK,
            message.unwrap_or("Drag it to its place"),
            W / 2,
            247,
        );
        let save = if owned {
            text!(18, "Place")
        } else {
            text!(18, "Place {}c", Pet::decor_price(item))
        };
        let buttons = [
            Some("Back"),
            if removable { Some("Remove") } else { None },
            Some(save.as_str()),
        ];
        for (i, button) in buttons.iter().enumerate() {
            let Some(label) = button else { continue };
            let i = i as i32;
            g.fill_round_rect(
                5 + i * 79,
                BTN_Y,
                72,
                BTN_H,
                8,
                if i == 2 { rgb(62, 112, 91) } else { BUTTON },
            );
            g.set_text_color(CREAM);
            g.draw_string(label, 41 + i * 79, BTN_Y + BTN_H / 2);
        }
        self.render_placement();
    }

    pub(super) fn render_placement(&mut self) {
        self.present(STAGE_Y, STAGE_H, |ui, g| {
            ui.draw_room(g, ui.darkness);
            let marker = rgb(252, 247, 221);
            let x = ui.decor_preview_x;
            g.fill_triangle(
                x - 5,
                ROOM_FLOOR_Y + 12,
                x + 5,
                ROOM_FLOOR_Y + 12,
                x,
                ROOM_FLOOR_Y + 4,
                marker,
            );
        });
    }

    pub(super) fn move_placement(&mut self, x: i32) {
        const MARGINS: [i32; 12] = [41, 60, 19, 33, 21, 16, 18, 15, 26, 20, 14, 17];
        let margin = MARGINS[self.placing_decor as usize];
        let position = x.clamp(margin, W - 1 - margin);
        if position == self.decor_preview_x {
            return;
        }
        self.decor_preview_x = position;
        self.render_placement();
    }

    pub(super) fn press_placement(&mut self, x: i32, y: i32) {
        if (STAGE_Y..STAGE_Y + STAGE_H).contains(&y) {
            self.move_placement(x);
            return;
        }
        if !(BTN_Y..BTN_Y + BTN_H).contains(&y) {
            return;
        }
        if x < 79 {
            self.mode = Mode::Shop;
            self.draw_shop(None);
            return;
        }
        let place = x >= 158;
        if !place && !self.pet.decor_placed(self.room_cat, self.placing_decor) {
            return;
        }
        if !self.pet.set_decor(
            self.room_cat,
            self.placing_decor,
            self.decor_preview_x as u8,
            place,
        ) {
            self.draw_placement(Some("Need coins or save unavailable"));
            return;
        }
        if self.placing_decor == Decor::Perch {
            if self.perch_goal {
                self.walk_target = lround(self.cat_x);
            }
            if self.other_perch_goal {
                self.other_walk_from = self.other_x;
                self.other_walk_to = self.other_x;
            }
            self.perch_goal = false;
            self.other_perch_goal = false;
        }
        self.mode = Mode::Shop;
        self.draw_shop(None);
    }

    pub(super) fn room_entries(&self, entries: &mut [i8; N + 2]) -> usize {
        let hosts = self.mode == Mode::Invite;
        let guests = self.mode == Mode::InviteGuest;
        let mut size = 0;
        for cat in 0..self.pet.count() {
            if (hosts || guests) && self.pet.home_room(cat) != cat {
                continue;
            }
            if guests && cat == self.host_draft {
                continue;
            }
            entries[size] = cat as i8;
            size += 1;
        }
        if !hosts && !guests {
            if self.pet.count() < MAX_CATS {
                entries[size] = SPARE_ENTRY;
                size += 1;
            }
            if self.pet.occupied_rooms() >= 2 || !self.family_room {
                entries[size] = INVITE_ENTRY;
                size += 1;
            }
        }
        size
    }

    pub(super) fn open_name(&mut self, return_to: Mode) {
        self.name_return = return_to;
        self.mode = Mode::Name;
        self.name_draft.clear();
        self.draw_name();
    }

    pub(super) fn draw_name(&mut self) {
        let g = &mut self.lcd;
        title(
            g,
            if self.creating_cat {
                "Name cat"
            } else {
                "Rename cat"
            },
        );
        g.set_font(Font::Font2);
        g.set_text_color(CREAM);
        for (i, &key) in KEYS.iter().enumerate() {
            let x = 6 + (i % 6) as i32 * KEY_W;
            let y = KEY_TOP + (i / 6) as i32 * KEY_H;
            g.fill_round_rect(x + 1, y + 1, KEY_W - 2, KEY_H - 2, 4, BUTTON);
            let letter = [key];
            let label = match key {
                b' ' => "Space",
                b'<' => "Del",
                _ => core::str::from_utf8(&letter).unwrap_or(""),
            };
            g.draw_string(label, x + KEY_W / 2, y + KEY_H / 2);
        }
        g.fill_round_rect(128, BACK_ROW_Y, 98, OPTION_ROW_H, 8, BUTTON);
        g.set_text_color(CREAM);
        if !self.creating_cat {
            g.fill_round_rect(14, BACK_ROW_Y, 98, OPTION_ROW_H, 8, BUTTON);
            g.draw_string("Cancel", 63, BACK_ROW_Y + OPTION_ROW_H / 2);
        }
        let confirm = text!(20, "Pay {} coins", RENAME_PRICE);
        g.draw_string(
            if self.creating_cat {
                "Next"
            } else {
                confirm.as_str()
            },
            177,
            BACK_ROW_Y + OPTION_ROW_H / 2,
        );
        self.draw_name_entry(None);
    }

    pub(super) fn draw_name_entry(&mut self, message: Option<&str>) {
        self.present(NAME_Y, NAME_H, |ui, g| {
            g.fill_rect(0, 0, W, NAME_H, BG);
            g.set_text_datum(Datum::MiddleCenter);
            g.set_font(Font::SansBold12);
            g.set_text_color(pal::INK);
            let shown = if !ui.name_draft.as_str().is_empty() {
                ui.name_draft.as_str()
            } else if ui.creating_cat {
                "Type a name"
            } else {
                ui.pet.name(ui.pet.selected())
            };
            g.draw_string(shown, W / 2, NAME_H / 2);
        });
        let message_x = 6 + 4 * KEY_W;
        let message_y = KEY_TOP + 4 * KEY_H;
        let g = &mut self.lcd;
        g.fill_rect(message_x, message_y, W - message_x, KEY_H, BG);
        if let Some(message) = message {
            g.set_text_datum(Datum::MiddleCenter);
            g.set_font(Font::Font0);
            g.set_text_color(pal::INK);
            g.draw_string(message, (message_x + W) / 2, message_y + KEY_H / 2);
        }
    }

    pub(super) fn draw_profile(&mut self, full: bool, message: Option<&str>) {
        if full {
            let g = &mut self.lcd;
            g.fill_rect(0, 0, W, HEADER_H, BG);
            g.set_text_datum(Datum::MiddleCenter);
            g.set_font(Font::SansBold12);
            g.set_text_color(pal::INK);
            g.draw_string(self.name_draft.as_str(), W / 2, HEADER_H / 2);
        }
        self.present(HEADER_H, PROFILE_H, |ui, g| {
            g.fill_screen(BG);
            g.fill_round_rect(24, 3, W - 48, 77, 12, deck::wall(ROOM_PAINTS[0]));
            g.fill_ellipse(W / 2 + 9, 72, 38, 4, shade(deck::wall(ROOM_PAINTS[0])));
            let mut preview = CatPose {
                scale: 0.65,
                ..CatPose::default()
            };
            color_cat(&mut preview, ui.draft_coat, ui.draft_features);
            art::draw_cat_sitting(g, W / 2 - 5, 73, &preview);
            g.set_font(Font::Font2);
            g.set_text_datum(Datum::MiddleCenter);
            let labels = ["Coat", "Body", "Ears", "Belly", "Gender"];
            let values = [
                COAT_NAMES[ui.draft_coat as usize],
                BODY_NAMES[ui.draft_features.body as usize],
                EAR_NAMES[ui.draft_features.ears as usize],
                BELLY_NAMES[ui.draft_features.belly as usize],
                GENDER_NAMES[ui.draft_gender as usize],
            ];
            for row in 0..5 {
                let y = PROFILE_Y + row as i32 * PROFILE_GAP;
                g.fill_round_rect(14, y, 42, PROFILE_ROW_H, 5, BUTTON);
                g.fill_round_rect(184, y, 42, PROFILE_ROW_H, 5, BUTTON);
                g.set_text_color(CREAM);
                g.draw_string("<", 35, y + PROFILE_ROW_H / 2);
                g.draw_string(">", 205, y + PROFILE_ROW_H / 2);
                g.set_text_color(pal::INK);
                g.draw_string(
                    text!(26, "{} {}", labels[row], values[row]).as_str(),
                    W / 2,
                    y + PROFILE_ROW_H / 2,
                );
            }
        });
        if full || message.is_some() {
            let footer_y = HEADER_H + PROFILE_H;
            self.present(footer_y, 320 - footer_y, |_, g| {
                g.fill_rect(0, 0, W, 320 - footer_y, BG);
                g.set_text_color(pal::INK);
                if let Some(message) = message {
                    g.draw_string(message, W / 2, 18);
                }
                for i in 0..2 {
                    let x = if i != 0 { 128 } else { 14 };
                    g.fill_round_rect(x, BACK_ROW_Y - footer_y, 98, OPTION_ROW_H, 8, BUTTON);
                    g.set_text_color(CREAM);
                    g.draw_string(
                        if i != 0 { "Start" } else { "Back" },
                        x + 49,
                        BACK_ROW_Y - footer_y + OPTION_ROW_H / 2,
                    );
                }
            });
        }
    }

    pub(super) fn draw_shelter(&mut self, message: Option<&str>) {
        self.present(0, 320, |ui, g| {
            let pet = &ui.pet;
            title(g, "Cat shelter");
            g.set_font(Font::Font2);
            g.set_text_color(pal::INK);
            g.draw_string(
                text!(
                    45,
                    "{} coins to adopt  |  {} saved",
                    Pet::price(Purchase::Adopt),
                    pet.coins()
                )
                .as_str(),
                W / 2,
                49,
            );
            for slot in 0..SHELTER_COUNT {
                let y = SHOP_ROW_Y + slot as i32 * SHOP_ROW_GAP;
                let cat = Pet::shelter_cat(ui.shelter_day, slot);
                let available = pet.shelter_available(ui.shelter_day, slot);
                g.fill_round_rect(
                    14,
                    y,
                    W - 28,
                    OPTION_ROW_H,
                    8,
                    if !available {
                        rgb(140, 126, 160)
                    } else if slot as i8 == ui.shelter_selection {
                        rgb(78, 119, 106)
                    } else {
                        BUTTON
                    },
                );
                let mut preview = CatPose {
                    scale: if cat.adult { 0.42 } else { 0.34 },
                    ..CatPose::default()
                };
                color_cat(&mut preview, cat.coat, Pet::default_features(cat.coat));
                art::draw_cat_sitting(g, 44, y + 44, &preview);
                g.set_font(Font::SansBold9);
                g.set_text_datum(Datum::MiddleLeft);
                g.set_text_color(CREAM);
                g.draw_string(cat.name, 78, y + 14);
                g.set_font(Font::Font2);
                g.draw_string(COAT_NAMES[cat.coat as usize], 78, y + 28);
                let text = text!(
                    45,
                    "{} {}",
                    if cat.gender == Gender::Male {
                        "Male"
                    } else {
                        "Female"
                    },
                    if cat.adult { "adult" } else { "kitten" }
                );
                g.set_font(Font::Font0);
                g.draw_string(
                    if available {
                        text.as_str()
                    } else {
                        "Adopted today"
                    },
                    78,
                    y + 41,
                );
            }
            g.set_text_datum(Datum::MiddleCenter);
            g.set_text_color(pal::INK);
            let message = message.or(if pet.count() >= MAX_CATS {
                Some("House full")
            } else if !pet.room_ready() {
                Some("Buy a spare room first")
            } else if ui.shelter_selection < 0 {
                Some("Choose a cat. Listings change daily.")
            } else {
                None
            });
            g.set_font(Font::Font2);
            if let Some(message) = message {
                g.draw_string(message, W / 2, 246);
            }
            let buttons = ["Back", "Rehome", "Adopt"];
            g.set_text_color(CREAM);
            for i in 0..3 {
                g.fill_round_rect(BTN_X[i], BACK_ROW_Y, BTN_W, OPTION_ROW_H, 8, BUTTON);
                g.draw_string(
                    buttons[i],
                    BTN_X[i] + BTN_W / 2,
                    BACK_ROW_Y + OPTION_ROW_H / 2,
                );
            }
        });
    }

    pub(super) fn rehome_entry(&self, mut index: i32) -> i32 {
        for cat in 0..self.pet.count() {
            if self.pet.can_rehome(cat) {
                if index == 0 {
                    return cat as i32;
                }
                index -= 1;
            }
        }
        -1
    }

    pub(super) fn draw_rehome(&mut self) {
        let first = self.rehome_entry(0);
        let page = self.rehome_page as i32;
        let mut cats = [-1i32; ROOMS_PER_PAGE as usize];
        for (row, cat) in cats.iter_mut().enumerate() {
            *cat = self.rehome_entry(page * ROOMS_PER_PAGE + row as i32);
        }
        let more = self.rehome_entry((page + 1) * ROOMS_PER_PAGE) >= 0;
        self.present(0, 320, |ui, g| {
            let pet = &ui.pet;
            title(g, "Rehome a cat");
            g.set_font(Font::Font2);
            g.set_text_color(pal::INK);
            g.draw_string(
                if first >= 0 {
                    "Choose a cat"
                } else {
                    "Keep at least one cat"
                },
                W / 2,
                50,
            );
            g.set_text_color(CREAM);
            for (row, &cat) in cats.iter().enumerate() {
                if cat < 0 {
                    break;
                }
                let y = ITEM_ROW_Y + row as i32 * ITEM_ROW_GAP;
                g.fill_round_rect(14, y, W - 28, ITEM_ROW_H, 7, BUTTON);
                let label = text!(
                    28,
                    "{}  |  {}",
                    pet.name(cat as u8),
                    stage_name(pet.stage_of(cat as u8))
                );
                g.draw_string(label.as_str(), W / 2, y + ITEM_ROW_H / 2);
            }
            if page > 0 {
                g.fill_round_rect(14, ROOM_NAV_Y, 72, ROOM_NAV_H, 6, BUTTON);
                g.draw_string("Prev", 50, ROOM_NAV_Y + ROOM_NAV_H / 2);
            }
            if more {
                g.fill_round_rect(154, ROOM_NAV_Y, 72, ROOM_NAV_H, 6, BUTTON);
                g.draw_string("Next", 190, ROOM_NAV_Y + ROOM_NAV_H / 2);
            }
            g.fill_round_rect(14, BACK_ROW_Y, W - 28, OPTION_ROW_H, 8, BUTTON);
            g.draw_string("Back", W / 2, BACK_ROW_Y + OPTION_ROW_H / 2);
        });
    }

    pub(super) fn draw_rehome_confirm(&mut self, message: Option<&str>) {
        self.present(0, 320, |ui, g| {
            let cat = ui.rehome_cat;
            let pet = &ui.pet;
            g.fill_screen(HEADER_BG);
            g.set_text_datum(Datum::MiddleCenter);
            g.set_text_color(CREAM);
            g.set_font(Font::SansBold12);
            g.draw_string("Rehome this cat?", W / 2, 70);
            let mut preview = CatPose {
                scale: cat_scale(pet.stage_of(cat)),
                ..CatPose::default()
            };
            dress_cat(&mut preview, pet, cat);
            art::draw_cat_sitting(g, W / 2, 159, &preview);
            g.draw_string(pet.name(cat), W / 2, 182);
            g.set_font(Font::Font2);
            g.draw_string(message.unwrap_or("Frees this cat's room slot."), W / 2, 219);
            g.draw_string("This is permanent.", W / 2, 241);
            g.fill_round_rect(14, BACK_ROW_Y, 98, OPTION_ROW_H, 8, rgb(78, 119, 106));
            g.fill_round_rect(128, BACK_ROW_Y, 98, OPTION_ROW_H, 8, rgb(151, 63, 77));
            g.draw_string("Cancel", 63, BACK_ROW_Y + OPTION_ROW_H / 2);
            g.draw_string("Rehome", 177, BACK_ROW_Y + OPTION_ROW_H / 2);
        });
    }

    pub(super) fn finish_rehome(&mut self, cat: u8) {
        if !self.pet.rehome(cat) {
            self.draw_rehome_confirm(Some("Cat could not be rehomed"));
            return;
        }
        let count = self.pet.count() as usize;
        let cat = cat as usize;
        for i in 0..N {
            if i >= cat {
                let live = i < count;
                // i + 1 stays in range whenever i < count < N.
                self.balls[i] = if live {
                    self.balls[i + 1]
                } else {
                    RoomBall::default()
                };
                self.room_light[i] = live && self.room_light[i + 1];
                self.room_shade[i] = live && self.room_shade[i + 1];
                self.interactions[i] = if live {
                    self.interactions[i + 1]
                } else {
                    Interaction::default()
                };
                self.wishes[i] = if live { self.wishes[i + 1] } else { Wish::None };
                self.wish_at[i] = if live { self.wish_at[i + 1] } else { 0 };
                self.gold_at[i] = if live { self.gold_at[i + 1] } else { 0 };
            }
            self.balls[i].play_at = 0;
            self.balls[i].invitation_at = 0;
            self.reactions[i] = Animation::default();
            self.laser_pounces[i].duration = 0;
        }
        self.wish_done_at = 0;
        self.feedback_cat = 255;
        self.enter_room(self.pet.selected(), -1);
        self.shelter_selection = -1;
        self.shelter_day = self.pet.shelter_day();
        self.mode = Mode::Shelter;
        self.draw_shelter(Some("Cat rehomed. Slot freed."));
    }

    pub(super) fn draw_confirm(&mut self, message: Option<&str>) {
        self.present(0, 320, |_, g| {
            g.fill_screen(HEADER_BG);
            g.set_text_color(CREAM);
            g.set_text_datum(Datum::MiddleCenter);
            g.set_font(Font::SansBold12);
            g.draw_string("Reset everything?", W / 2, 80);
            g.set_font(Font::Font2);
            g.draw_string("Deletes all cats, rooms, and coins", W / 2, 132);
            g.draw_string("Clears Wi-Fi and touch settings", W / 2, 157);
            if let Some(message) = message {
                g.draw_string(message, W / 2, 205);
            }
            g.fill_round_rect(14, BACK_ROW_Y, 98, OPTION_ROW_H, 8, rgb(78, 119, 106));
            g.fill_round_rect(128, BACK_ROW_Y, 98, OPTION_ROW_H, 8, rgb(151, 61, 77));
            g.set_text_color(CREAM);
            g.draw_string("Cancel", 63, BACK_ROW_Y + OPTION_ROW_H / 2);
            g.draw_string("Erase all", 177, BACK_ROW_Y + OPTION_ROW_H / 2);
        });
    }
}
