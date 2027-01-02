---
description: The weather, the wind and the air quality in Sioul's status line - the weather at a place you choose, now and hour by hour, the wind's speed and where it comes from, the air's level in a word, and one line for effort outdoors only when the air, a pollen or desert dust is high; the air turned off in Settings.
---

# The weather and the air

## In short {#in-short}

- The status line shows the weather now at a place you choose and, where the window has room, the wind and the air in words. A click shows the next four hours and the parts of the days to come.
- The wind says its speed and where it comes from, "22 km/h, from the west", and an arrow shows where it goes: enough to see whether a ride out, and the way back, meet it in the face.
- One line for effort outdoors appears only when something is high, and says what and from when: "Outdoor effort: high grass pollen this afternoon." Nothing high, no line.
- The air is said in a word, from "Air: good" to "Air: extremely poor". The status line says the air now, or the worse air to come with its hour, "Air: moderate from 12:00"; good or fair air shows only where there is room.
- **Settings ▸ Display ▸ Weather ▸ Show the air quality, pollen and desert dust** turns the air off, and stops asking for it.

## Choosing a place {#choosing-a-place}

Click the weather in the status line (on a phone, tap it): without a place, it offers to choose one. Type a town or a village and press Enter, then choose it among the places of that name, each with its region and country. **Change the place**, at the bottom of the pop-up, does it again. The place is used for the weather and the air alone.

## What the pop-up shows {#the-pop-up}

- **Now**, then the **next four hours**, then the **parts of the days to come** (this evening, tonight, tomorrow morning…): each with its weather's icon, its temperature (the lowest and highest over a part of a day), a raindrop with the chance of rain when it is 20 % or more and, under them, [the wind](#the-wind) and [the air](#the-air-in-words) (over a part of a day, its worst hour's).
- **The line for effort outdoors**, under them, only when something is high.
- **What sets the air's level** in the next hours, fine particles or ozone for instance, and what the scale is.
- **Where the data comes from**: Open-Meteo for the weather; Open-Meteo and the Copernicus Atmosphere Monitoring Service for the air.
- **Change the place**.

The forecast is fetched again when it is half an hour old, while Sioul runs; the air, pollens and dust with it, in the same round. After some hours without a network, the pop-up says when it was fetched; after a day, the status line no longer says its wind.

## The wind {#the-wind}

"22 km/h, from the west": the wind's speed, ten metres above the ground, and where it **comes from**, in words. The arrow beside it shows where it **goes**, the north being up: a wind from the west pushes the arrow to the right. Riding west, you have it in the face; coming back, behind you. Every row says its own, so the hours of a ride out and of the way back compare. When you go by bike, the day's plan counts this wind in your rides ([The day](tasks.md#the-day)).

- **Calm wind**: under 6 km/h, no direction is given.
- **Gusts** are said only when they matter: from 40 km/h, and at least 10 km/h above the wind itself.
- **Over a part of a day**, the lowest and highest speeds, and the direction the wind keeps; "changing direction" when one of its hours comes from an eighth of a turn or more away from it.
- **In the status line**, the wind of the hour under way shows where the window has room, unless it is calm. The pop-up always has it, and a screen reader hears it on the weather's button.

Sioul's plan does not use it: the travel times you set stay as they are.

## The air's level {#the-air-in-words}

The air is the European Air Quality Index, hour by hour: six bands, from the cleanest to the most polluted, each named as the European Environment Agency names it (in French, as France's ATMO index does). They are:

| Index | Said |
|---|---|
| up to 20 | Air: good |
| up to 40 | Air: fair |
| up to 60 | Air: moderate |
| up to 80 | Air: poor |
| up to 100 | Air: very poor |
| beyond 100 | Air: extremely poor |

From moderate on, the word is coloured, warmer from poor on: the colour only helps, the word says it all. The status line says the air of the hour under way; when one of the next four hours is worse, and moderate or more, it says that one with its hour, "Air: moderate from 12:00". Good or fair air shows only where there is room. On a phone's line, moderate air or worse goes under the temperature when it does not fit beside it, and the worse air to come gives way to the air now where its hour does not fit; on the narrowest ones it is in the pop-up and on the phone's card.

## The line for effort outdoors {#effort-outdoors}

It looks at the rows the pop-up shows, and names each thing that is high, with the first row it is high in:

| What | Said from |
|---|---|
| The air | moderate air or worse |
| A pollen (alder, birch, grass, mugwort, olive, ragweed) | its "high" level, over the row (a part of a day: its mean) |
| Desert dust | 45 µg/m³ |

"Outdoor effort: moderate air from 15:00, high grass pollen this afternoon." When the air gets worse later, both are said: "moderate air now, poor air from 13:00". It says what is high and when, nothing more: you know what an effort outdoors costs you, and when to move it. Pollens are measured in Europe only, in their season; elsewhere the line speaks of the air and dust alone.

**On the phone's card** on the home screen ([The window and signing in](first-steps.md)), the same line shows above the weather while something is high in that hour's cells, and changes with the hours. Under the weather, one line says the wind now and the air: "22 km/h, from the west · Air: good". When the card is small, or the phone's text large, good air leaves it first, then the gusts, then where the wind comes from, which the arrow still shows.

## Turning the air off {#hiding-the-air}

**Settings ▸ Display ▸ Weather ▸ Show the air quality, pollen and desert dust**: untick it, and the air, pollens and dust are no longer asked for nor shown, anywhere, and what was kept of them is removed. Tick it again to have them back. The setting travels with your other settings to your other devices.

## What leaves your device {#what-leaves-your-device}

With a place chosen, Sioul asks Open-Meteo for the forecast, the wind with it, and for the air, pollens and dust in one request to another of its services, with that place's coordinates alone, rounded to two decimals (about a kilometre), at most every half hour; no account, no key. To find a place, the name you type goes to Open-Meteo's search. Without a place, or with the air quality off, nothing is asked for the air ([Privacy and security](privacy-security.md)).

## With an AI agent {#with-an-ai-agent}

An agent you connect ([Using an AI agent](ai-agent.md)) reads the weather and the air as Sioul last fetched them, with every value: each hour's temperature, wind, chance of rain and air, each pollutant's measure, the dust and the pollens, and the same line as the window. It turns **Show the air quality, pollen and desert dust** on or off only when you ask it to, and the window says so, with **Undo**.

## Why it works this way {#why-it-works-this-way}

- **Hour by hour, for every place.** The European Air Quality Index is computed from hourly measures of each pollutant since the European Environment Agency revised it in December 2024, its bands drawn from the World Health Organization's 2021 guidelines (fine particles: 5 µg/m³ over a year, 15 over a day). France's ATMO index is a day's index, published for today and tomorrow, and its numbers are those of the European index before that revision; France's national air council asked in May 2026 that it be adapted to the revised one. To move an outing by an hour or two, and anywhere, Sioul uses the European index hour by hour, from Open-Meteo, and names its bands in French as the ATMO index does.
- **A word that says what it measures.** "Fair" alone beside a temperature did not say what was fair, and an icon has to be learnt. "Air: fair" says it at once, and a screen reader says the same. The raindrop says which number is the chance of rain.
- **The wind in words, the arrow as a help.** An arrow alone is read both ways, where the wind comes from or where it goes. The words settle it, and the arrow is then seen at a glance.
- **What is high, not what to do.** From moderate air on, the European Environment Agency asks sensitive people to consider reducing intense activities outdoors, and everyone from poor air on; pollen levels are classed by the share of allergic people with symptoms (MeteoSwiss: alder and birch high from 70 grains/m³, grass from 50, mugwort from 15, ragweed from 11; olive beyond 200 for the Spanish Aerobiology Network); and studies find no single threshold that fits everyone. So the line names the level and the time, for any effort, a walk, a ride, a run or carrying shopping, and leaves the rest to you. It makes no medical claim.
- **Calm.** Exercise outdoors keeps more benefit than harm except in very polluted air: in a model of fine particles against the benefits of activity, half an hour of cycling a day broke even only at 160 µg/m³ (Tainio et al. 2016), far beyond the worst band's limit of 140. So good and fair air have no colour, no level raises an alarm, and there is no line at all while nothing is high.
- **Asked with the weather, set in Settings.** The air, pollens and dust come in one request, made in the same round as the forecast's, never alone, with the same coordinates. The weather shows on every page, so its switch lives in Settings, once; the card keeps only the weather.

More in [what the research says](../dev/research.md), finding 98, and in the developers' note on [the weather and the air](../dev/weather.md).
