# Cat care and health rates

Food measures fullness. When Food drops, the cat gets hungrier. Food, Play, Energy, Love, and Health each range from 0% to 100%. All changes below are **percentage points**. For example, a meal raises Food from 40% to 65%.

## Difficulty settings

Open **Setup → Care difficulty**. The drain control is 20%, 35%, 50%, 75%, or 100%. The gains control is 50%, 75%, 100%, 125%, or 150%. Default is **20% drain and 125% gains**, including after upgrading. Multiply the base rates below by the corresponding setting. Continuous changes average out over multiple minutes; immediate care actions are rounded toward zero to the nearest tenth of a point. Treatment amounts, Love, bond, and stat thresholds stay fixed.

## While the game runs

Stats tick once per minute for every cat, including cats in other rooms. Menus and the idle clock still count. The device tracks aging and illness scheduling across powered-off time when it has synced Wi-Fi time. Food, Play, Energy, and Health drain only on powered simulation ticks.

| Cat state | Food per minute | Play per minute | Energy per minute |
| --- | ---: | ---: | ---: |
| Awake | −0.4 | −0.5 | −0.3 |
| Asleep | −0.2 | −0.1 | +2.0 |

Love has no passive drain. Cats automatically fall asleep at **3% Energy or below** and wake at **100% Energy**. The Sleep/Wake button changes state immediately. At **100% drain and gains**, a full hour awake costs 24 Food, 30 Play, and 18 Energy points. A cat starting at 40% Energy needs 30 minutes asleep to reach 100%; during that nap, it loses 6 Food and 3 Play points.

At the **default settings**, awake rates are −0.08 Food, −0.1 Play, and −0.06 Energy points per minute. Asleep rates are −0.04 Food, −0.02 Play, and +2.5 Energy points per minute. An eight-hour powered night spent awake costs about **38.4 Food, 48 Play, and 28.8 Energy** points. Starting from 100% across those meters leaves roughly 62% Food, 52% Play, and 71% Energy. A cat put to bed wakes automatically when Energy reaches 100%, then uses the awake rates. Turning the device off pauses needs drain.

## What changes Health at 100% rates

The game checks Health after updating Food, Play, and Energy on each tick.

| Condition | Health change |
| --- | ---: |
| Food below 20%, Play below 15%, **or** Energy below 10% | −0.5 per minute total, even if several needs are low |
| Food above 50%, Play above 50%, **and** Energy above 40% | +0.3 per minute |
| Between those thresholds | No change from needs |
| Illness | Additional −0.2 per minute |
| Medicine | +25 when the cat is well again, costs 20 coins for both doses |
| Rest only | +25 when the cat is well again, free |
| Vet visit | +45 immediately and clears illness, costs 55 coins |

Illness adds to the normal Health calculation. At the defaults, critical needs cost 0.1 Health per minute, illness adds a 0.04-point loss per minute, and healthy recovery averages +0.375 per minute. A sick cat with all three needs met gains a net **+0.1 Health per minute**. A sick cat with any critical need loses a net **−0.7 per minute**. The next illness is scheduled 14 to 21 days after setup, adoption, birth, or recovery. Every minute with Food below 25%, Play below 20% or Love below 25 brings it two minutes closer. Only one cat is ill at a time.

An illness is a cold, a tummy ache or a sore paw. The second medicine dose is due four hours after the first, and the cat is well four hours after that. Rest alone takes four days. A sore paw left untreated for 24 hours can only be treated by the vet. A cat with Health below 30% can look unwell from low stats. That is not an illness and needs no treatment.

## Actions and social play at 100% rates

| Action | Immediate effect |
| --- | --- |
| New kitten or shelter adoption | Starts at 70 Food, 60 Play, 80 Energy, 90 Health, and 70 Love |
| Feed | +25 Food, +3 Energy. Costs 5 coins. Cat must be awake and at 90% Food or below |
| Successful minigame play bonus | +20 Play, −12 Energy, −6 Food. Cat must be awake and have at least 15% Energy |
| Pet | +5 Play, +1 Love while awake, at most once every 2 seconds |
| Brush | +7.5 Play, +1 Love while awake. Shares the 2-second cooldown with petting |
| Fulfill an active wish | +6 Play, +2 Love in addition to any action effect |
| Give a box toy | Fun, doubled for the favourite, and +1 Love for the first gift of the day |
| Start a break after too much interaction | −2 Love and a 12-second break |
| Keep interacting during a break | −4 Love per penalty, at least 1.5 seconds apart. Restarts the 12-second break |
| Two cats play on a visit | Each gets +6.5 Play and −3 Energy. Their shared bond gets +6 |
| Two cats squabble | Each gets −4 Play and −1.8 Energy. Their shared bond gets −8 |

The minigame play bonus requires 3 points in Bug Hunt or Fish Catch, or a win in Mouse Maze or Toy Tidy. Minigame rewards and wish bonuses are independent of this play bonus. Bug Hunt and Fish Catch can complete an active play wish with at least one catch.

An unattended ball and idle animations have no direct stat effect. Scratching can fulfill an active play wish when you tap the post to send the cat over. Autonomous scratching earns no wish reward. The ball can complete an active play wish if the selected cat responds within 9 seconds of you moving or placing it. A successful feather pounce, a friendly visit, or finishing a board game can also complete a play wish. Winning Yarn Rally or Treat Team earns 4 coins and applies the friendly visit effects to both cats. Petting, brushing, reaching the perch, and putting a cat to sleep can fulfill the corresponding wish. A visit wish is fulfilled by arranging a meeting with the specific cat named in the wish. Love rewards from wishes apply once per wish.

Bond and Love are separate. Love measures the cat’s affection for you. Bond measures the relationship between two cats and ranges from −100 to +100. Unrelated opposite-gender adult cats can pair at a bond of +60, and partnered cats can have a kitten from +84 if the eight-room household has an unreserved slot. A purchased spare room is reserved for adoption; newborns use their parents’ rooms until they are one week old, then move into the room reserved for them at birth.
