//! What CyberCat's shop sells, what is already owned, and the coins to spend. Buying happens on the board.

use crate::cats::{Art, Page};
use crate::*;

/// Each tab of the board's shop: names and prices, in the order of `shop.png`.
const SHOP: [(&str, &[(&str, u32)]); 4] = [
    (
        "Toys",
        &[
            ("Laser pointer", 48),
            ("Feather wand", 38),
            ("Toy ball", 30),
        ],
    ),
    (
        "Room",
        &[
            ("Show-off shelf", 60),
            ("Window perch", 65),
            ("Woven rug", 36),
            ("Hanging plant", 30),
            ("Cat bed", 52),
            ("Scratching post", 44),
            ("Lamp", 56),
            ("Wall picture", 38),
            ("Potted plant", 42),
            ("Drawers", 74),
            ("Fern", 48),
            ("Succulent", 36),
            ("Flowers", 54),
            ("Wall color", 0),
        ],
    ),
    (
        "Clothes",
        &[
            ("Bandana", 30),
            ("Bow", 38),
            ("Scarf", 46),
            ("Bell", 54),
            ("Vest", 68),
            ("Cap", 58),
            ("Raincoat", 64),
            ("Sweater", 62),
            ("Flower", 34),
            ("Party hat", 40),
        ],
    ),
    (
        "Cats",
        &[
            ("Rename cat", 35),
            ("Cat shelter", 450),
            ("Spare room", 240),
        ],
    ),
];
pub const ITEMS: usize = 30;
const SHELF: usize = 3;
const PAINT: usize = 16;
/// The board's outfit number of each piece of clothing. 7 is the crown, which only a box holds.
const OUTFITS: [u32; 10] = [1, 2, 3, 4, 5, 6, 8, 9, 10, 11];
const MAX_CATS: usize = 8;

/// What to say in place of a price, and which cats have it when only some do.
fn owned(status: &Status, item: usize) -> (Option<&'static str>, Option<String>) {
    let yours = |owned: bool| (owned.then_some("Yours"), None);
    let full = status.cats.len() >= MAX_CATS;
    match item {
        0..SHELF => yours(status.toys >> item & 1 != 0),
        SHELF => yours(status.shelf),
        // Furniture is bought for one cat's room.
        4..PAINT => {
            let has: Vec<_> = status
                .cats
                .iter()
                .filter(|cat| cat.decor >> (item - 4) & 1 != 0)
                .map(|cat| cat.name.as_str())
                .collect();
            if has.is_empty() || has.len() == status.cats.len() {
                yours(!has.is_empty())
            } else {
                let verb = if has.len() == 1 { "has" } else { "have" };
                (None, Some(format!("{} {verb} it", has.join(", "))))
            }
        }
        PAINT => (Some("Free"), None),
        17..27 => yours(status.clothes >> OUTFITS[item - 17] & 1 != 0),
        27 => (None, None),
        29 if status.spare_room => (Some("Ready"), None),
        _ => (full.then_some("House full"), None),
    }
}

pub fn coins_line(status: Option<&Status>) -> String {
    match status.and_then(|s| s.coins) {
        Some(1) => "1 coin".to_owned(),
        Some(coins) => format!("{coins} coins"),
        None => "Update CyberCat to see your coins".to_owned(),
    }
}

#[component]
pub fn Shop(page: RwSignal<Page, LocalStorage>) -> impl IntoView {
    let state = use_local_context::<State>().expect("app state");
    let status = state.status;
    let art = state.shop.clone();
    let coins = Memo::new(move |_| status.with(|s| s.as_ref().and_then(|s| s.coins)));
    let mut first = 0;
    let sections = SHOP
        .into_iter()
        .map(|(name, items)| {
            let start = first;
            first += items.len();
            let tiles = items
                .iter()
                .enumerate()
                .map(|(i, &(name, price))| {
                    let art = art.clone();
                    view! { ShopTile(art=art,index=start + i,name=name,price=price,coins=coins) }
                        .into_view()
                })
                .collect::<Vec<_>>();
            view! {
                column(class="shop-section") {
                    text(class="section") {{name}}
                    if move ||name == "Room" && status.with(|s| s.as_ref().is_some_and(|s| s.cats.len() > 1)) {
                        text(class="hint") {"Furniture is bought for one cat's room."}
                    }
                    row(class="finds") {{tiles}}
                }
            }
            .into_view()
        })
        .collect::<Vec<_>>();
    view! {
        row(class="toggle-row") {
            Button(variant=ButtonVariant::Secondary,class="fit",on:click=move |_|page.set(Page::List)) {"‹ Cats"}
        }
        text(class="title") {"Shop"}
        column(class="deck") {
            text(class="deck-label") {"To spend"}
            text(class="deck-title") {{move ||status.with(|s| coins_line(s.as_ref()))}}
            text(class="deck-label") {"To buy something, open Shop on CyberCat."}
        }
        {sections}
    }
}

#[component]
fn ShopTile(
    art: Art,
    index: usize,
    name: &'static str,
    price: u32,
    coins: Memo<Option<u32>>,
) -> impl IntoView {
    let state = use_local_context::<State>().expect("app state");
    let status = state.status;
    let state = Memo::new(move |_| {
        status.with(|s| {
            s.as_ref()
                .filter(|s| s.coins.is_some())
                .map_or((None, None), |s| owned(s, index))
        })
    });
    let done = move || state.with(|s| s.0.is_some());
    let short = move || coins.get().is_some_and(|coins| coins < price);
    let line = move || {
        state.with(|s| match s.0 {
            Some(said) => said.to_owned(),
            None => match coins.get() {
                Some(coins) if coins < price => format!("{coins}/{price}"),
                _ => price.to_string(),
            },
        })
    };
    let url = art.0[index][0].url();
    view! {
        column(class="find shop-tile") {
            {zgui::elements::image().class("find-art").src(url).alt(Some(name.to_string())).into_view()}
            text(class="find-name") {{name}}
            row(class="shop-price") {
                if move ||!done() {
                    box(class="coin") {}
                }
                text(class="shop-cost",class:shop-owned=done,class:shop-short=move ||!done() && short()) {{line}}
            }
            if move ||state.with(|s| s.1.is_some()) {
                text(class="shop-who") {{move ||state.with(|s| s.1.clone().unwrap_or_default())}}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn status(extra: &str) -> Status {
        let cat = |name: &str, decor: u32| {
            format!(
                r#"{{"name":"{name}","stage":"adult","decor":{decor},"food":1,"play":1,"energy":1,"health":1,"love":1,"sleeping":false,"sick":false,"needsVet":false}}"#
            )
        };
        serde_json::from_str(&format!(
            r#"{{"schema":2{extra},"cats":[{},{}]}}"#,
            cat("Miso", 0b11),
            cat("Bean", 0b10)
        ))
        .unwrap()
    }

    #[test]
    fn shop_matches_the_board() {
        let items: Vec<_> = SHOP.iter().flat_map(|(_, items)| *items).collect();
        assert_eq!(items.len(), ITEMS);
        let list = |range: std::ops::Range<usize>| {
            let prices: Vec<_> = items[range].iter().map(|item| item.1.to_string()).collect();
            prices.join(", ")
        };
        let pet = include_str!("../../firmware/rust/src/pet.rs");
        let clothes = format!("[0, {}, 0, {}]", list(17..23), list(23..27));
        for wanted in [
            "Purchase::Laser => 48,".to_owned(),
            "Purchase::Feather => 38,".to_owned(),
            "Purchase::Ball => 30,".to_owned(),
            "Purchase::Adopt => 450,".to_owned(),
            "RENAME_PRICE: u16 = 35;".to_owned(),
            "ROOM_PRICE: u16 = 240;".to_owned(),
            format!("[{}]", list(4..PAINT)),
            clothes,
        ] {
            assert!(pet.contains(&wanted), "{wanted}");
        }
        let life = include_str!("../../firmware/rust/src/life.rs");
        assert!(life.contains(&format!("SHELF_PRICE: u16 = {};", items[SHELF].1)));
        let ui = include_str!("../../firmware/rust/src/ui/mod.rs");
        for (name, _) in &items[..PAINT] {
            assert!(ui.contains(name) || *name == "Show-off shelf", "{name}");
        }
    }

    #[test]
    fn owned_items_replace_their_price() {
        let s = status(r#","coins":120,"toys":2,"clothes":258,"shelf":true,"spareRoom":true"#);
        assert_eq!(coins_line(Some(&s)), "120 coins");
        let said = |item| owned(&s, item).0;
        assert_eq!(
            (said(0), said(1), said(SHELF)),
            (None, Some("Yours"), Some("Yours"))
        );
        assert_eq!(owned(&s, 4), (None, Some("Miso has it".to_owned())));
        assert_eq!((said(5), said(6)), (Some("Yours"), None));
        assert_eq!(
            (said(17), said(18), said(23)),
            (Some("Yours"), None, Some("Yours"))
        );
        assert_eq!((said(28), said(29)), (None, Some("Ready")));
    }

    #[test]
    fn older_firmware_has_no_coins() {
        assert_eq!(status("").coins, None);
        assert_eq!(
            coins_line(Some(&status(""))),
            "Update CyberCat to see your coins"
        );
    }
}
