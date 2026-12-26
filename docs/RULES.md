# How Magic works, for building this client

Notes from the Magic Comprehensive Rules effective November 6, 2026. Rule numbers are in
parentheses so you can look up the exact wording. The current file is at
<https://magic.wizards.com/en/rules>. Rule numbers can shift between releases.

## The two rules that beat the others

- A card's text beats the rulebook when they conflict (101.1).
- "Can't" beats "can" (101.2).

If several players must choose at once, the active player chooses first, then the others in
turn order. This is called APNAP order and it comes up everywhere (101.4).

## Setup

| | Normal game | Commander |
|---|---|---|
| Deck | at least 60 cards in constructed, up to 4 of each card except basic lands | exactly 100 with the commander, one of each card except basic lands (903.5) |
| Life | 20 (103.4) | 40 (903.7) |
| Hand | 7 | 7 |
| Extra | sideboard of up to 15 in constructed | the commander starts in the command zone; the deck may only use its color identity |

**Mulligan (103.5):** shuffle your hand away, draw seven again, then put one card on the bottom
for each mulligan taken. With three or more players, the first mulligan is free (103.5c).

**First turn:** in a two-player game, the starting player skips their first draw. With more
players nobody skips it (103.8), apart from the first team in Two-Headed Giant.

## Zones (400-408)

| Zone | Whose | Who can see it | Ordered |
|---|---|---|---|
| Library | each player | nobody | yes |
| Hand | each player | its owner | no |
| Graveyard | each player | everyone | yes |
| Battlefield | shared | everyone | no |
| Stack | shared | everyone | yes, last in is first out |
| Exile | shared | everyone, unless exiled face down | no |
| Command | shared | everyone | no |

Rules the code has to respect:

- A card always goes to its **owner's** library, hand or graveyard (400.3).
- A card that changes zones becomes a **new object**. Counters, tapped state and effects are
  forgotten (400.7).
- Instants and sorceries can't enter the battlefield (400.4a). Lands are never cast (305.9).
- Anyone may count any library or hand, and read any graveyard (401.3, 402.3, 404.2).
- **Owner** and **controller** are separate. Only things on the battlefield or the stack have a
  controller, with a few exceptions such as emblems (109.4).

## The board

The rules only ask that permanents sit in front of whoever controls them (403.1). The rest of
this layout is table custom:

```
+--------+--------------------------------+---------+---------+
| name   | creatures, planeswalkers,      | library | command |
| life   | battles   (nearest the middle) |         |         |
| poison +-----------------+--------------+---------+---------+
| cmdr   | lands           | artifacts,   | grave-  | exile   |
| damage | (nearest you)   | enchantments | yard    |         |
+--------+-----------------+--------------+---------+---------+
```

Opponents' sides are flipped so everyone's creatures face the middle. Seats run clockwise, which
is turn order. The stack is shared, so it has its own panel.

## Card types

| Type | When you can cast or play it | Where it goes |
|---|---|---|
| Land | your main phase, stack empty, one per turn; doesn't use the stack (305) | battlefield |
| Creature, artifact, enchantment, planeswalker, battle | your main phase, stack empty | battlefield |
| Sorcery | your main phase, stack empty | graveyard after resolving |
| Instant | whenever you have priority | graveyard after resolving |

- **Creatures** can't attack or use {T} abilities until you have controlled them since your turn
  began (302.6).
- **Planeswalkers** enter with loyalty counters. Each may use one loyalty ability per turn, at
  sorcery timing. Damage removes loyalty (306).
- **Battles** enter with defense counters and have a protector who defends them (310).
- **Auras** must stay attached to something legal or they go to the graveyard. **Equipment**
  just comes off and stays on the battlefield (303.4, 301.5).
- **Tokens** are permanents but not cards. They stop existing outside the battlefield (111).

## The turn (500-514)

| Phase | Step | What happens automatically | Priority? |
|---|---|---|---|
| Beginning | Untap | phasing, day/night check, untap your permanents | no |
| | Upkeep | nothing | yes |
| | Draw | draw a card | yes |
| Main 1 | | Sagas gain a lore counter | yes |
| Combat | Beginning | choose a defending player, if the format needs it | yes |
| | Declare attackers | choose attackers and what each attacks; tap them | yes |
| | Declare blockers | defenders choose blockers | yes |
| | Combat damage | assign damage, then deal it all at once | yes |
| | End of combat | nothing | yes |
| Main 2 | | nothing | yes |
| Ending | End | nothing | yes |
| | Cleanup | discard to seven; damage and "until end of turn" effects wear off | normally no |

- Unspent mana disappears at the end of every step and phase (500.5).
- With no attackers, the blockers and damage steps are skipped (508.8).
- With first strike or double strike in combat, there are two damage steps (510.4).

## Priority and the stack

This is the core loop for a networked client.

1. Do the step's automatic actions.
2. Check state-based actions, and repeat until nothing changes (704.3).
3. Put waiting triggered abilities on the stack in APNAP order. If there were any, go to 2.
4. The active player gets priority. They may act, and they keep priority afterwards, or pass.
5. When **everyone passes in a row**, the top item of the stack resolves and the active player
   gets priority again. If the stack was empty, the step ends (117.4).

**Casting a spell (601.2):** move it to the stack, choose modes, X and optional costs, choose
targets, work out the total cost, make mana, pay. If any part is illegal, everything is undone (734).

**Resolving (608):** if every target has become illegal, the spell does nothing. Otherwise follow
the text in order, using whatever targets are still legal.

**Doesn't use the stack:** playing a land, mana abilities, turning a face-down creature up,
state-based actions, and paying for special actions such as suspend, foretell and plot (116, 405.6).

Three kinds of ability (602-604):

- **Activated:** written "cost: effect".
- **Triggered:** starts with when, whenever or at.
- **Static:** simply true, all the time.

## Combat details

- An attacker stays blocked even if its blocker leaves. It then deals no damage unless it has
  trample (509.1h, 510.1c).
- With several blockers, the attacker's controller divides the damage among them freely (510.1c).
- With several opponents, each attacker can attack a different player. Each defender blocks only
  what is attacking them (802).
- Damage marked on a creature stays until cleanup (120.6).

## State-based actions (704.5)

Checked every time someone would get priority. The most common:

- A player loses at 0 or less life, at 10 poison counters, or after drawing from an empty library.
- A creature with 0 or less toughness goes to the graveyard.
- A creature with lethal damage, or damage from a deathtouch source, is destroyed.
- A planeswalker with 0 loyalty, or a battle with 0 defense, goes to the graveyard.
- Two legendary permanents with the same name under one player: keep one (the legend rule).
- An illegally attached Aura goes to the graveyard, and Equipment falls off.
- +1/+1 and -1/-1 counters on the same permanent cancel out in pairs.

## Commander (903)

- Each cast from the command zone costs {2} more than the last. This is the commander tax (903.8).
- When a commander would go to a graveyard, exile, hand or library, its owner may put it in the
  command zone instead (903.9).
- 21 combat damage from the **same** commander over the game means you lose (903.10a).
- When a player leaves, everything they own leaves too (800.4a).

## The hard parts, if you want the client to enforce rules

1. **Layers (613).** Continuous effects apply in a fixed order: copy, control, text, type, color,
   abilities, power/toughness. Ties go by timestamp, unless one effect depends on another.
2. **Replacement effects (614-616).** "Instead" and "enters with" change an event before it
   happens. If several apply, the affected player picks the order.
3. **Triggers that look back (603.10).** "When this dies" uses how things were just before.
4. **Card text.** Every card is its own small program, and there are tens of thousands of them.
