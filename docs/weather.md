# The weather and the air

The status line carries the weather at a place you choose, and beside it the wind, the air quality, the pollens and desert dust, so that an outing or an effort outdoors can be moved a little sooner or later, or given more time: rain showers, bad air and pollen peaks come and go within hours, and a wind in the face slows a ride. The user guide's page is [The weather and the air](https://sioul.aurelienpierre.com/guide/weather.html); the research is [research.md](research.md), finding 98.

## What shows where

- **The status line** (`qml/WeatherApplet.qml`): the weather now, an icon and a temperature; then, in words, what the line's room allows (`room`, reckoned by `StatusLine.qml` from what each part asks), the most needed first: the air from moderate on, now or in the next four hours ("Air: moderate", "Air: moderate from 12:00", « Air : dégradé dès 12:00 »), the wind now unless it is calm (an arrow, "22 km/h, from the west", « 22 km/h, d’ouest »), its gusts when they matter, good or fair air. On a computer's line, however narrow its window, moderate air always shows; on a phone's, where it does not fit beside the temperature, it goes under it, cut short at the end rather than left out from 80 points on; the worse air ahead only whole, since without its hour it would read as now's: where it does not fit, now's own air is said, from moderate on. The air said there is now's, as the wind and the temperature are and as the pop-up's first row and the phone's card say it; only when one of the next four hours is worse, and moderate or more, is that said instead, the worst of them, with the hour it begins (`air::short`). A notice said lately takes its room back from the wind and good air first, then from the weather; the line that offers to close the day, where it fits whole, keeps its room too (`sentenceKept`). Its tip and its name for screen readers carry the wind, the air and the line for effort whole, whatever shows.
- **The pop-up** (a click on it): the place; from three hours old on, when the forecast was fetched (`WeatherView::fetched`: a computer long offline); then now, the next four hours and the parts of the days to come (this evening, tonight, tomorrow morning…). Each row has its weather icon, its temperature, the chance of rain from 20 % behind a raindrop (`raindrop-symbolic`, named "Chance of rain: 40 %"); under them, the wind then, its arrows in one column so that a ride out and the way back compare at a glance, and the air in words (over a part of a day, its worst hour's), at the row's end or, where both do not fit, under the wind. Below the rows: the line for effort outdoors only when something is high; what sets the air's level in the next hours ("fine particles (PM2.5)", `AirLine::leads`); what the scale is and its six names; the credits; **Change the place**. No setting on the card.
- **The air is a word, never a sign to decode**: "Air: good" to "Air: extremely poor" (`Slot::air`). Its colour only helps: muted below moderate, the window's warm colour at moderate, its stronger one from poor on (`airColour`, by `Slot::air_band`).
- **The phone's card on the home screen** (`homecard.rs`, `HomeCardToday.java`): each hour of the card carries `air`, the line for effort over that hour's own cells (the hour under way, the next four, the next four parts of the day), "" when nothing is high; Java shows it on the line above the weather (the view that says "No forecast yet." without a forecast). Under the weather, one line: now's wind, its arrow and its words, and the air of the hour under way (`now.wind`, `now.air`). It takes two lines at best: when longer, or when the card's height is short, good or fair air goes first, then the gusts, then where the wind comes from, which its arrow shows (`HomeCardToday.Cell.beneath`); the wind's speed stays, and the air from moderate on too (on a third line in the largest text on a narrow card), unless the line for effort above says it already and there is no room for both. As the card shrinks, the whole line is left out only after the parts of the day. Its description for screen readers is always whole. An older Java ignores these fields; a card an older Sioul wrote has no wind.
- **Agents** (MCP): `weather` reads it all, `edit_config` reads and writes the switch ([mcp.md](mcp.md)).

## Where it comes from

Two services of Open-Meteo, no key, no account (`sioul_sync::weather`):

| What | Host | Asked for |
|---|---|---|
| The forecast | `api.open-meteo.com/v1/forecast` | 72 hours (temperature, chance of rain, WMO code, day or night, rain, gusts, the wind's speed and direction at 10 m) and 9 days (`weather::query`) |
| The air | `air-quality-api.open-meteo.com/v1/air-quality` | 72 hours of the European Air Quality Index, each pollutant's own index and its concentration in µg/m³ (PM2.5, PM10, nitrogen dioxide, ozone, sulphur dioxide), the desert dust near the ground (µg/m³) and six pollens (alder, birch, grass, mugwort, olive, ragweed; grains/m³), all in the one request (`air::query`) |

They are two services on two hosts, and the forecast's cannot give the air: one request each, made in the same round (`backend::update_weather`), never the air alone. The round runs when the forecast or the air kept is half an hour old, from the window's minute; nothing while `SIOUL_DEMO` is set. Each answer is kept in the state folder, `weather.json` and `air.json` (`weather::cache_in`, `air::cache_in`), read by the window, the phone's card and agents. A new place removes both; the air switched off removes `air.json`.

The pollens and the dust added about 4 KB of numbers to that answer (72 hours of seven more values), no request: the air's switch covers them with the index. The pollens come only from CAMS's European model, in season, four days ahead: elsewhere, and out of season, the answer says null and nothing is said of them (checked on 16 December 2026: Geneva's pollens 0.0, Montréal's null; Open-Meteo's documentation, read the same day: "Only available in Europe during pollen season with 4 days forecast").

The coordinates go rounded to two decimals (about a kilometre), as the forecast's already did. The air's data is CAMS's (Copernicus Atmosphere Monitoring Service): its European model (0.1°, about 11 km, hourly, four days) where it covers, its global one elsewhere (0.4°, three-hourly); Open-Meteo's `domains=auto` chooses. Where an hour has no value, the nearest within an hour and a half stands for it (`AirForecast::near`).

## The wind

`sioul_core::wind`. Open-Meteo's `wind_speed_10m` (km/h) and `wind_direction_10m` (degrees clockwise from the north, where the wind comes **from**) are the wind at the hour's stamp, as the temperature is; its `wind_gusts_10m` are the strongest of the hour that **ends** at the stamp, so an hour's row takes its gusts from the next stamp.

- **Where it comes from in words, where it goes by the arrow**, in eight directions: a wind from the west says "from the west" and its arrow points right, up being the north. Half the readers take an arrow the other way, so it never shows without its words.
- **Calm** under 6 km/h (Beaufort 2 begins there: felt on the face, vanes turn): "Calm wind", no direction, and nothing in the status line.
- **Gusts** only from 40 km/h, what a dry-weather task waits out by default, and 10 km/h over the wind.
- **A part of a day** says its lowest and highest speeds and the direction it keeps: the mean of its winds as vectors. When an hour's felt wind is an eighth of a turn or more off that mean, or the mean is short beside its winds (two halves at right angles), it says "changing direction", with no arrow.
- **An old forecast's wind is not now's**: past 24 hours, as the phone's card leaves such a forecast, the status line says no wind (`WeatherView::aged`); the pop-up's rows keep it, under when it was fetched.
- **Unknown is not calm**: an hour with no wind in the answer, or a forecast kept before the wind was asked for, says nothing. A speed with no direction is said alone.

The day's plan reads the same wind for its rides by bicycle ([tasks.md](tasks.md#the-wind-on-a-ride)).

## The index, its bands and its words

The European Air Quality Index of the European Environment Agency, with the bands it revised after the WHO's 2021 guidelines (in force since 10 December 2024), computed by Open-Meteo from hourly concentrations of each pollutant, the worst of them giving the index:

| Index | Band | English | French (the ATMO index's qualifiers) | PM2.5 | PM10 | NO₂ | O₃ | SO₂ |
|---|---|---|---|---|---|---|---|---|
| 0–20 | good | Air: good | Air : bon | 0–5 | 0–15 | 0–10 | 0–60 | 0–20 |
| 20–40 | fair | Air: fair | Air : moyen | 5–15 | 15–45 | 10–25 | 60–100 | 20–40 |
| 40–60 | moderate | Air: moderate | Air : dégradé | 15–50 | 45–120 | 25–60 | 100–120 | 40–125 |
| 60–80 | poor | Air: poor | Air : mauvais | 50–90 | 120–195 | 60–100 | 120–160 | 125–190 |
| 80–100 | very poor | Air: very poor | Air : très mauvais | 90–140 | 195–270 | 100–150 | 160–180 | 190–275 |
| beyond 100 | extremely poor | Air: extremely poor | Air : extrêmement mauvais | beyond 140 | beyond 270 | beyond 150 | beyond 180 | beyond 275 |

Concentrations in µg/m³, hourly, as Open-Meteo documents them. Open-Meteo interpolates the index between the limits, so a limit belongs to the band below it (`air::Band::of`): PM2.5 at 15 µg/m³, the WHO's 24-hour level, is still fair.

French uses the ATMO index's six qualifiers, which Atmo France says are the European index's own; the numbers are the European index's, hourly, not the ATMO index of the day (finding 98 says why).

## The line for effort outdoors, and what each part rests on

`air::effort` looks at the rows the pop-up shows (the hour under way, the next four hours, the parts of the days; on the phone's card, that hour's own cells) and names each thing high once, with the first row it is high in, the air once more for each worse band it reaches later ("moderate air now, poor air from 13:00"):

| What | High from | Its source |
|---|---|---|
| The air | moderate (index above 40), the worst hour of the row | the EEA: from moderate, sensitive people consider reducing intense activities outdoors; from poor, everyone with symptoms; Atmo France, from « dégradé »: limit intense physical activity |
| A pollen | its "high" class, on the row's mean: alder and birch 70, grass 50, mugwort 15, ragweed 11 grains/m³; olive beyond 200 | MeteoSwiss, "Threshold values for pollen load classes of allergenic pollen types" (classes on the mean daily concentration: low, moderate, high, very high; olive not classed there); the Spanish Aerobiology Network for olive (Galán et al., 2007: low 1–50, moderate 51–200, high beyond 200), as the City of Zaragoza's pollen page gives it (read on 16 December 2026) |
| Desert dust | 45 µg/m³ at the row's worst hour | the WHO's 24-hour level for PM10 (2021), where PM10 alone makes the index moderate |

"Outdoor effort: moderate air from 15:00, high grass pollen this afternoon." (« Effort dehors : air dégradé dès 15:00, pollens de graminées élevés cet après-midi. »). When nothing is high, there is no line: a sentence that says nothing is not written. The line says what is high and when, never what to do, never a sport, a vehicle or a person's state: each person knows what an effort costs them and maps it to their own plans. When dust is high from the same row as the air, the dust stands for it: it is what makes the air bad then.

The classes are daily means; the line applies them to a row's mean, an hour's row being that hour, so a peak hour may be said where the day's mean would stay under the class. That errs toward saying it. The thresholds are the most widely published national ones; sensitivity varies a lot between people (a systematic review of pollen thresholds found no consensus, Steckling-Muschack et al., Aerobiologia 2021), which is one more reason the line names the level and leaves the rest to each person.

The pollutant that sets the index at the worst hour is said under the pop-up's rows (`AirLine::leads`) and in the agents' answer (`AirLine::mostly`).

The air is always said in the status line from moderate on (`Band::matters`), and good or fair air only where there is room to spare: moderate is where the agencies' advice for exercise changes.

## The setting

`[weather] air_quality` (`config::WeatherSettings::air_quality`): on unless `false`; it covers the index, the pollens and the dust, which come in one request. Its one place is **Settings ▸ Display ▸ Weather** ("Show the air quality, pollen and desert dust", `settings::for_view("parameters")`): the weather shows in the status line of every page, so its setting is a global one, and a card keeps no switch or help text (the window's rules; 16 December 2026). The place stays chosen at the weather itself (**Change the place**), the only place it is set. Off: nothing is asked of the air's service, nothing is shown, and `air.json` is removed, off the window's thread (`backend::weather_air_turned`). It travels with `config.toml`; an older Sioul skips the line, and still shows its own switch on its card.

## Agents

- `weather` (read-only, `mcp/weather.rs`): the place and its coordinates, `air_quality`, the forecast kept (every field of each hour and day, the wind among them, each hour's moment beside its Unix time), the air kept (every field of each hour: the index, each pollutant's concentration and own index, the desert dust, the six pollens, the band, the pollutant that sets it), and the window's view with its words (each row's air and band, its wind, the chance of rain, the line for effort). Nothing is fetched: what the window kept, with when it was fetched. The weather is no one's thing, as the moment now is not: no project's switch keeps it from agents.
- `edit_config` lists, reads and writes `weather.air_quality`, said in the window with Undo, as its other settings.

## Credits

Open-Meteo's data is CC BY 4.0, credited where shown ("Weather data by Open-Meteo.com"); the air's credit adds the Copernicus Atmosphere Monitoring Service, as its licence asks ("Air quality by Open-Meteo.com, generated using Copernicus Atmosphere Monitoring Service information 2026", the year of the data), linked to Open-Meteo's page of the Air Quality API.

## Not done

- **France's ATMO index of the day**, per commune: daily, not hourly; the national API asks for an account; a regional network's open data covers its own region alone. The European index serves everyone, hour by hour.
- **Thresholds per person** (a pollen someone reacts to, asthma): one uniform line, which names the level and leaves the rest to each person.
- **The UV index**, which the same service offers.
- **Pollution episodes declared by a prefecture**: their measures are local and written elsewhere.

## Checked

`cargo test -p sioul-core air` (a saved answer for Geneva read field by field, `tests/fixtures/weather/open-meteo-air.json`; hours without an index; pollens and dust read, null where the model has none, an older cache read; the bands and their limits; the nearest hour; `the_line_for_effort`: nothing when nothing is high, each pollen and part of a day in both languages, the order things start in, dust standing for the air; what sets the index; the credit), `cargo test -p sioul-core wind` (the eight directions and their arrows, calm, unknown, the gusts, a part of a day), `cargo test -p sioul-core weather` (`the_wind_beside_the_hours`: the hour under way, the gusts of the hour that begins, an older forecast; `the_air_beside_the_hours`: each row's band and name, the rain's name, the line over the rows, the phone card's, nothing without the air), `cargo test -p sioul-core settings` (`the_air_quality_switch_is_in_settings_look`), `cargo test -p sioul-app homecard` (`the_air_is_said_above_the_weather_when_it_matters`), `cargo test -p sioul-cli mcp::tests::an_agent_reads_the_weather_and_the_air`, the QML test `tst_weatherair.qml` (the status line at each room, a phone's, the name for screen readers, calm and unknown winds, a word per row, the raindrop and its name, the line for effort, off, an older forecast), `tst_linepopups.qml` (the wind gives way to a notice before the weather does), `android/jvm-checks/CardCheck.java` (the line above the weather while it lasts; the wind and the air under it, what goes first when the place is short).
