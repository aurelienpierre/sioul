# The weather and the air

The status line carries the weather at a place you choose, and beside it the air quality, so that a trip by bicycle or on foot can be moved a little sooner or later: rain showers and bad air both come and go within hours. The user guide's page is [The weather and the air](https://sioul.aurelienpierre.com/guide/weather.html); the research is [research.md](research.md), finding 98.

## What shows where

- **The status line** (`qml/WeatherApplet.qml`): the weather now, and where the window has room the next two hours, each as an icon and a temperature. The air there in two words ("Moderate air", « Air dégradé ») only while the hour under way or one of the next four is moderate or worse, and never on a narrow window (a phone): the line keeps its room for the rest. Its tip and its name for screen readers carry the air's line.
- **The pop-up** (a click on it): now, the next four hours, then the parts of the days to come (this evening, tonight, tomorrow morning…), each with its icon, temperature, chance of rain from 20 %, and the air's word ("moderate"; over a part of a day, its worst hour's). Under them, one line for cycling over the hour under way and the next four, what sets the index while it matters ("Mostly fine particles (PM2.5)."), the credits, the switch **Show the air quality** and what it asks of whom.
- **The phone's card on the home screen** (`homecard.rs`, `HomeCardToday.java`): each hour of the card carries `air`, the same line, only while it asks for an easy ride; Java shows it on the line above the weather (the view that says "No forecast yet." without a forecast). An older Java ignores the field; a card an older Sioul wrote has none.
- **Agents** (MCP): `weather` reads it all, `edit_config` reads and writes the switch ([mcp.md](mcp.md)).

## Where it comes from

Two services of Open-Meteo, no key, no account (`sioul_sync::weather`):

| What | Host | Asked for |
|---|---|---|
| The forecast | `api.open-meteo.com/v1/forecast` | 72 hours (temperature, chance of rain, WMO code, day or night) and 9 days (`weather::query`) |
| The air | `air-quality-api.open-meteo.com/v1/air-quality` | 72 hours of the European Air Quality Index, each pollutant's own index and its concentration in µg/m³: PM2.5, PM10, nitrogen dioxide, ozone, sulphur dioxide (`air::query`) |

They are two services on two hosts, and the forecast's cannot give the air: one request each, made in the same round (`backend::update_weather`), never the air alone. The round runs when the forecast or the air kept is half an hour old, from the window's minute; nothing while `SIOUL_DEMO` is set. Each answer is kept in the state folder, `weather.json` and `air.json` (`weather::cache_in`, `air::cache_in`), read by the window, the phone's card and agents. A new place removes both; the air switched off removes `air.json`.

The coordinates go rounded to two decimals (about a kilometre), as the forecast's already did. The air's data is CAMS's (Copernicus Atmosphere Monitoring Service): its European model (0.1°, about 11 km, hourly, four days) where it covers, its global one elsewhere (0.4°, three-hourly); Open-Meteo's `domains=auto` chooses. Where an hour has no value, the nearest within an hour and a half stands for it (`AirForecast::near`).

## The index, its bands and its words

The European Air Quality Index of the European Environment Agency, with the bands it revised after the WHO's 2021 guidelines (in force since 10 December 2024), computed by Open-Meteo from hourly concentrations of each pollutant, the worst of them giving the index:

| Index | Band | English | French (the ATMO index's qualifiers) | PM2.5 | PM10 | NO₂ | O₃ | SO₂ |
|---|---|---|---|---|---|---|---|---|
| 0–20 | good | Good air | Air bon | 0–5 | 0–15 | 0–10 | 0–60 | 0–20 |
| 20–40 | fair | Fair air | Air moyen | 5–15 | 15–45 | 10–25 | 60–100 | 20–40 |
| 40–60 | moderate | Moderate air | Air dégradé | 15–50 | 45–120 | 25–60 | 100–120 | 40–125 |
| 60–80 | poor | Poor air | Air mauvais | 50–90 | 120–195 | 60–100 | 120–160 | 125–190 |
| 80–100 | very poor | Very poor air | Air très mauvais | 90–140 | 195–270 | 100–150 | 160–180 | 190–275 |
| beyond 100 | extremely poor | Extremely poor air | Air extrêmement mauvais | beyond 140 | beyond 270 | beyond 150 | beyond 180 | beyond 275 |

Concentrations in µg/m³, hourly, as Open-Meteo documents them. Open-Meteo interpolates the index between the limits, so a limit belongs to the band below it (`air::Band::of`): PM2.5 at 15 µg/m³, the WHO's 24-hour level, is still fair.

French uses the ATMO index's six qualifiers, which Atmo France says are the European index's own; the numbers are the European index's, hourly, not the ATMO index of the day (finding 98 says why).

## The line, and what each part rests on

`air::line` looks at the hour under way and the next four (the window's and the card's), takes the worst of them, and says:

| Worst band | The advice | Its source |
|---|---|---|
| good, fair | "ride as usual" (« roulez comme d’habitude ») | the EEA: "Enjoy your usual outdoor activities" for everyone; Atmo France, from good to fair (« bon à moyen »): be active outdoors, by bicycle among others |
| moderate, poor, very poor | "ride easy, on short trips" (« roulez tranquille, sur des trajets courts ») | Atmo France, from degraded to extremely bad (« dégradé à extrêmement mauvais »): « privilégier des trajets courts et moins intenses pour les déplacements en vélo », « limiter les activités physiques intenses »; the EEA: sensitive people consider reducing intense outdoor activities from moderate on, everyone with symptoms from poor on |
| extremely poor | "ride less, short and easy" (« roulez moins, court et tranquille ») | the EEA: "Reduce physical activities outdoors" for everyone; Atmo France: being active outdoors stays possible, shorter and easier |

While the air is good or fair, the line names no hour: riding as usual holds for all five. From moderate on it says until when ("Moderate air until 13:00: …") when the hour under way is among those that ask for an easy ride and they end within the five, or from when ("… from 13:00: …") when they start later; all five, no hour. The words stay calm and factual: the band's own name, never a colour, never a warning; nothing medical beyond the agencies' own advice. The pollutant that sets the index at the worst hour is said apart, small, while it matters.

The air is said in the status line and on the phone's card only from moderate on (`Band::matters`): that is where the agencies' advice for exercise changes.

## The setting

`[weather] air_quality` (`config::WeatherSettings::air_quality`): on unless `false`. Its one place is the weather's pop-up, under the air's line, as the place itself is chosen there (the window's rule of one canonical place per setting). Off: the air is neither asked for nor shown, and `air.json` is removed. It travels with `config.toml`; an older Sioul skips the line.

## Agents

- `weather` (read-only, `mcp/weather.rs`): the place and its coordinates, `air_quality`, the forecast kept (every field of each hour and day, each hour's moment beside its Unix time), the air kept (every field of each hour: the index, each pollutant's concentration and own index, the band, the pollutant that sets it), and the window's view with its words. Nothing is fetched: what the window kept, with when it was fetched. The weather is no one's thing, as the moment now is not: no project's switch keeps it from agents.
- `edit_config` lists, reads and writes `weather.air_quality`, said in the window with Undo, as its other settings.

## Credits

Open-Meteo's data is CC BY 4.0, credited where shown ("Weather data by Open-Meteo.com"); the air's credit adds the Copernicus Atmosphere Monitoring Service, as its licence asks ("Air quality by Open-Meteo.com, generated using Copernicus Atmosphere Monitoring Service information 2026", the year of the data), linked to Open-Meteo's page of the Air Quality API.

## Not done

- **France's ATMO index of the day**, per commune: daily, not hourly; the national API asks for an account; a regional network's open data covers its own region alone. The European index serves everyone, hour by hour.
- **A setting for sensitive people** (asthma, a heart condition), whose advice starts earlier: one uniform line for now.
- **Pollen, the UV index**, which the same service offers.
- **Pollution episodes declared by a prefecture**: their measures are local and written elsewhere.

## Checked

`cargo test -p sioul-core air` (a saved answer for Geneva read field by field, `tests/fixtures/weather/open-meteo-air.json`; hours without an index; the bands and their limits; the nearest hour; the line in English and French; what sets the index; the credit), `cargo test -p sioul-core weather` (`the_air_beside_the_hours`: each hour's and part's word, the line, the phone card's, none without the air), `cargo test -p sioul-app homecard` (`the_air_is_said_above_the_weather_when_it_matters`), `cargo test -p sioul-cli mcp::tests::an_agent_reads_the_weather_and_the_air`, the QML test `tst_weatherair.qml` (the line's two words only when it matters and never narrow, the pop-up's words, line and switch, off and on without a forecast), `android/jvm-checks/CardCheck.java` (the air's line above the weather while it lasts).
