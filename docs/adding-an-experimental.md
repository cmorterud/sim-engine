# Adding an experimental

An experimental (a T4 unit) is designed in a few lines and gets every other stat from the model. You choose what it is; the model works out how tough it is, how hard it hits, how far it reaches, how big it is, and so on, by the same rules every other unit follows, carried one tier on. [How balance works](how-balance-works.md) explains those rules.

## 1. Write its entry

Add it to [`data/experimentals.toml`](../data/experimentals.toml):

```toml
[[experimental]]
id = "my_walker"             # its key in the unit data
name = "My Walker"
domain = "land"              # land or navy
movement = "land"            # land: land, hover or seabed; navy: naval
role = "heavy"               # line, heavy or artillery
cost = 7200                  # materiel
speed_over_line = 0.5        # its top speed over its domain's T3 line unit's
answer = "t3_strategic_bomber" # the unit that should beat it at equal cost
weapons = [
    { job = "surface", kind = "gun", share = 0.8 },   # gun, laser or artillery
    { job = "air", kind = "gun", share = 0.2 },       # at aircraft: gun or flak
]
```

What you choose, and what each choice does:

| Field | What it sets |
| --- | --- |
| `domain`, `movement` | Who its line is (the Heavy Walker on land, the Battleship at sea), and where it can go. |
| `role` | How its strength splits between health and damage: `heavy` is tougher for its damage than `line`, `artillery` outranges by the artillery multiple. |
| `cost` | Its materiel. Energy and build time follow from it. |
| `speed_over_line` | Its speed. On land its reach grows with it: a faster unit closes faster, so it reaches further. At sea its reach does not depend on speed: its guns reach the Battleship's carried one tier on (about 3,400 for a line role, 14% past the Battleship's 2,990), and its anti-air the Battleship's anti-air the same way. |
| `weapons` | What its damage is for and how it is split. Shares add to 1. |
| `answer` | The unit you intend to beat it. The model checks that it does. |

## 2. Run the model

From the repository:

```
cargo run --release -- --balance-derive experimental my_walker
```

It prints a card, every stat with the rule behind it, and writes the unit into `data/units.toml` between `# experimental begin: my_walker` and `# experimental end: my_walker`. Run it again after any change to the entry or to the targets; it replaces the block.

Its strength is solved, not chosen: it is as strong as it needs to be to beat an equal cost of its domain's T3 line unit keeping 40% of its own materiel (the bottom of `[counters] winner_survivors`). The card says how it does against its answer. If the answer does not win, the card warns you: pick another answer or change the design.

## 3. Check it

`tests/experimentals_test.rs` fails if a block in `data/units.toml` is not what the model works out today, so an experimental can never drift from its entry.

## What the model does for it

- **Spread fire.** Its guns fire at the T3 line's reload from as many turrets as keep every shot to a Medium Tank's health, and each turret picks a target its others are not already shooting. A swarm of cheap units does not waste its fire.
- **Flak.** Anti-air can be `flak` instead of `gun`: it reaches as far as gun anti-air would, and bursts and spreads as the Mobile Flak's shells do (80 wide), so it thins a massed air attack. On a 9,000-materiel test ship at sea, torpedo bombers at equal cost still won with flak, keeping 0.73 against 0.97 with gun anti-air.
- **Size.** Its radius is the ground an equal cost of its T3 line units would stand on. Units wider than the battleship path around gaps too narrow for them.
- **Veterancy.** It ranks up and regenerates at the experimentals' rates.

## Limits for now

- Air experimentals wait for a T4 anti-air rule.
- Weapons are guns, lasers, artillery and anti-air flak; missiles, ground blasts and shields come later.
- The simulation holds numbers up to 524,287, so a very tough experimental tops out around 12,000 materiel.
- Until it has a model of its own, it is drawn as a placeholder (a walker's body on heavy legs on land, a battleship's hull at sea, glowing red) at its own size, with its kind's map icon under four red tech bars, and no portrait on its button.
