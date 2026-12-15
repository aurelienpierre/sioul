---
description: The weather and the air quality in Sioul's status line - the weather at a place you choose, now and hour by hour, and beside it the air, in a few calm words for a ride by bicycle or on foot, from the European Air Quality Index; said in the line only when the air asks for an easy ride, and hidden with one switch.
---

# The weather and the air

## In short {#in-short}

- The status line shows the weather at a place you choose: now and, where the window has room, the next two hours. A click shows the next four hours and the parts of the days to come.
- Beside the weather, the air quality, for a trip by bicycle or on foot that you could move a little sooner or later: its word beside each hour, and one line for the hours to come, such as "Moderate air until 13:00: ride easy, on short trips."
- The status line says the air only when it asks for an easy ride (moderate air or worse); good or fair air stays in the pop-up.
- **Show the air quality**, in the weather's pop-up, hides it and stops asking for it.

## Choosing a place {#choosing-a-place}

Click the weather in the status line (on a phone, tap it): without a place, it offers to choose one. Type a town or a village and press Enter, then choose it among the places of that name, each with its region and country. **Change the place**, at the bottom of the pop-up, does it again. The place is used for the weather and the air alone.

## What the pop-up shows {#the-pop-up}

- **Now**, then the **next four hours**, then the **parts of the days to come** (this evening, tonight, tomorrow morning…): each with its weather's icon, its temperature (the lowest and highest over a part of a day), the chance of rain when it is 20 % or more, and the air then, in a word ("fair", "moderate"; over a part of a day, its worst hour's).
- **The air's line**, under them: the air over the hour under way and the next four, and what to do with it on a bicycle. While the air is moderate or worse, what sets it, small: "Mostly fine particles (PM2.5)."
- **Where the data comes from**: Open-Meteo for the weather; Open-Meteo and the Copernicus Atmosphere Monitoring Service for the air.
- **Show the air quality**, and **Change the place**.

The forecast is fetched again when it is half an hour old, while Sioul runs; the air with it, in the same round.

## The air, in words {#the-air-in-words}

The air is the European Air Quality Index, hour by hour: six bands, from the cleanest to the most polluted, each named as the European Environment Agency names it (in French, as France's ATMO index does).

| Band | The line says | What it rests on |
|---|---|---|
| Good air, fair air | "ride as usual" | Enjoy your usual outdoor activities (European Environment Agency) |
| Moderate air, poor air, very poor air | "ride easy, on short trips" | Prefer short and less intense trips by bicycle, limit intense physical activity; being active outdoors stays possible (Atmo France) |
| Extremely poor air | "ride less, short and easy" | Reduce physical activities outdoors (European Environment Agency) |

- **When the air changes within the hours to come**, the line says until when, or from when: "Moderate air until 13:00: ride easy, on short trips." means that it is moderate now and better from 13:00; "Poor air from 15:00" means better until then.
- **In the status line**, the air shows in two words ("Moderate air") beside the weather only while the hour under way or one of the next four is moderate or worse. On a narrow window and on a phone, the line keeps its room: the air is in the pop-up, and on the phone's card.
- **On the phone's card** on the home screen ([The window and signing in](first-steps.md)), the air's line shows above the weather while it asks for an easy ride, and changes with the hours.
- If you have asthma, a heart condition, or feel the air (sore eyes, a cough, a sore throat), the agencies advise easier efforts sooner, and asking a health professional in case of discomfort.

## Hiding the air quality {#hiding-the-air}

Untick **Show the air quality** in the weather's pop-up: the air is no longer asked for nor shown, anywhere, and what was kept of it is removed. Tick it again to have it back. The setting travels with your other settings to your other devices.

## What leaves your device {#what-leaves-your-device}

With a place chosen, Sioul asks Open-Meteo for the forecast, and for the air on another of its services, with that place's coordinates alone, rounded to two decimals (about a kilometre), at most every half hour; no account, no key. To find a place, the name you type goes to Open-Meteo's search. Without a place, or with the air quality off, nothing is asked for the air ([Privacy and security](privacy-security.md)).

## With an AI agent {#with-an-ai-agent}

An agent you connect ([Using an AI agent](ai-agent.md)) reads the weather and the air as Sioul last fetched them, with every value: each hour's temperature, chance of rain and air, each pollutant's measure, and the same line as the window. It turns **Show the air quality** on or off only when you ask it to, and the window says so, with **Undo**.

## Why it works this way {#why-it-works-this-way}

- **Hour by hour, for every place.** The European Air Quality Index is computed from hourly measures of each pollutant since the European Environment Agency revised it in December 2024, its bands drawn from the World Health Organization's 2021 guidelines (fine particles: 5 µg/m³ over a year, 15 over a day). France's ATMO index is a day's index, published for today and tomorrow, and its numbers are those of the European index before that revision; France's national air council asked in May 2026 that it be adapted to the revised one. To move a trip by an hour or two, and anywhere, Sioul uses the European index hour by hour, from Open-Meteo, and names its bands in French as the ATMO index does.
- **The agencies' words, not ours.** The advice is the European Environment Agency's and Atmo France's, for everyone: as usual while the air is good or fair; shorter and easier trips by bicycle, and fewer intense efforts, from moderate on; fewer efforts outdoors when it is extremely poor. Sioul adds no advice of its own and makes no medical claim.
- **Calm.** Exercise outdoors keeps more benefit than harm except in very polluted air: in a model of fine particles against the benefits of activity, half an hour of cycling a day broke even only at 160 µg/m³ (Tainio et al. 2016), far beyond the worst band's limit of 140. So the line says how to ride, never not to, uses the band's own name, no colour and no alarm, and stays out of the status line while there is nothing to change.
- **Asked with the weather.** The air is on another service of Open-Meteo, so it takes a request of its own; it is made in the same round as the forecast's, never alone, with the same coordinates.

More in [what the research says](../dev/research.md), finding 98, and in the developers' note on [the weather and the air](../dev/weather.md).
