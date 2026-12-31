//! When a take tied to a meal falls due (docs/health.md, "Medicines"):
//! before the meal, when eating starts, or after it ends, from where the
//! day has that meal. The take keeps its clock time in `health.toml`: that
//! time stays the dose's key, its record's `due`, and what a Sioul that does
//! not know the ties reminds at. Only `Dose::at` moves, worked out here at
//! each read and never written.
//!
//! The days are read once by whoever loads the health file for the doses
//! (`laid_around`), and attached to it (`Health::with_meals`); a health file
//! read without them has every dose at its clock time.

use crate::medicine_extras::{AFTER, BEFORE, TakeTie};
use crate::needs::{ChainRules, Days, Kept, Needs};
use jiff::Zoned;
use jiff::civil::{Date, Time};
use jiff::tz::TimeZone;
use std::collections::BTreeMap;

/// What goes beside the health file's own values in `Health` and is never
/// part of the file: neither written nor compared (two health files are the
/// same whatever was attached to each), as `needs::ChainSet`.
#[derive(Debug, Clone, Default)]
pub struct Beside<T>(pub T);

impl<T> PartialEq for Beside<T> {
    fn eq(&self, _: &Beside<T>) -> bool {
        true
    }
}

impl<T> std::ops::Deref for Beside<T> {
    type Target = T;
    fn deref(&self) -> &T {
        &self.0
    }
}

/// The meals of the days around now, as each day has them: yesterday, today
/// and the next two days as the day's chain lays them (a meal moved, started
/// by hand, pushed past an event, taken out for want of room); any other day
/// from its own changes, without the chain. Empty (`default`): no meal is
/// known, every dose falls due at its clock time.
#[derive(Debug, Clone, Default)]
pub struct MealsLaid {
    /// None: nothing known.
    zone: Option<TimeZone>,
    needs: Needs,
    days: Days,
    /// The days laid by their chain: each day's own blocks.
    laid: BTreeMap<Date, Vec<Kept>>,
}

/// How many days after today are laid by their chain (`laid_around`).
pub const LAID_AHEAD: i64 = 2;

/// The meals around `now` (`MealsLaid`). `held` gives a day's held times,
/// what its meals move past (events with their margins, Unix seconds), and
/// `rules` the chain's presets, both as the window lays the day
/// (`Needs::chain_on`). With meals off, nothing is laid: every tie then
/// reads as its meal gone.
pub fn laid_around(needs: &Needs, days: &Days, held: &dyn Fn(Date) -> Vec<(i64, i64)>, rules: &ChainRules, now: &Zoned) -> MealsLaid {
    let zone = now.time_zone();
    let mut laid = BTreeMap::new();
    if needs.meals_on {
        let today = now.date();
        let dates = std::iter::once(today.yesterday().ok()).chain((0..=LAID_AHEAD).map(|n| today.checked_add(jiff::Span::new().days(n)).ok())).flatten();
        for date in dates {
            let chain = needs.chain_on(date, zone, days, &held(date), rules);
            laid.insert(date, needs.laid_blocks(date, zone, days, &chain));
        }
    }
    MealsLaid { zone: Some(zone.clone()), needs: needs.clone(), days: days.clone(), laid }
}

/// The meal a dose follows, for its words.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct DoseMeal {
    /// The meal's own name (`needs::Block::id`).
    pub id: String,
    /// Its place's key that day ("meal:1"), as the day's blocks name it.
    pub key: String,
    /// The meal's day: the evening before for a take past midnight that follows dinner.
    #[serde(skip)]
    pub day: Date,
    /// Its name as set; "" for the usual one.
    pub name: String,
    /// `medicine_extras::BEFORE`, `WITH` or `AFTER`.
    pub when: String,
    /// The tie's minutes (before: before eating starts; after: after the meal ends).
    pub minutes: u32,
    /// The meal is not that day (taken out, « Not today », not that weekday,
    /// no room left): the dose is at the meal's usual time all the same.
    pub off: bool,
}

/// When a tied take falls due, and the meal it follows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Due {
    /// Unix seconds.
    pub at: i64,
    pub meal: DoseMeal,
}

fn at(date: Date, time: Time, zone: &TimeZone) -> Option<i64> {
    date.to_datetime(time).to_zoned(zone.clone()).ok().map(|z| z.timestamp().as_second())
}

fn time_of(text: &str) -> Option<Time> {
    let (hour, minute) = text.trim().split_once(':')?;
    Time::new(hour.trim().parse().ok()?, minute.trim().parse().ok()?, 0, 0).ok()
}

impl MealsLaid {
    /// Whether any day is known here.
    pub fn known(&self) -> bool {
        self.zone.is_some()
    }

    /// When the take set for `clock` (its time on the clock, that day) falls
    /// due, tied as `tie` says:
    ///
    /// | That day, the meal is | The dose falls due |
    /// |---|---|
    /// | there, as usual or moved | before: `minutes` before eating starts; with: when it starts; after: `minutes` after its end |
    /// | started by hand | before and with: at that moment; after: at its end |
    /// | started by hand far before its usual time (`far_early`) | at the meal's usual time, counted the same way |
    /// | not that day | at the meal's usual time in the settings, counted the same way |
    ///
    /// **Which day's meal**: the one, among the day before the take's, its
    /// own and the day after, whose usual moment for this take is the
    /// nearest to the take's clock time (its own day's at equal distance). A
    /// take at 00:45 tied to « two hours after dinner » follows the dinner of
    /// the evening before, so that its key names the same night as on a
    /// device that does not know the tie, and as before it was tied.
    ///
    /// None, the take then falls due at its clock time: nothing known here,
    /// meals switched off, the meal gone from the settings, or a tie this
    /// version does not read.
    pub fn due_at(&self, clock: &Zoned, tie: &TakeTie) -> Option<Due> {
        let zone = self.zone.as_ref()?;
        if !self.needs.meals_on || !tie.known() {
            return None;
        }
        let index = self.needs.meal_ids().iter().position(|id| *id == tie.meal)?;
        let block = self.needs.meals.get(index)?;
        let key = format!("meal:{index}");
        let minutes = tie.counted() * 60;
        // The take's moment on a usual day, its meal that of `date`.
        let usually = |date: Date| -> Option<i64> {
            let usual = time_of(&block.at).and_then(|time| at(date, time, zone))?;
            Some(match tie.when.as_str() {
                BEFORE => usual - minutes,
                AFTER => usual + i64::from(block.minutes + block.after) * 60 + minutes,
                _ => usual,
            })
        };
        // Which day's meal, by the clock's wall time alone, so that a day of 23 or 25 hours chooses as any other.
        let own = clock.date();
        let wall = i64::from(clock.hour()) * 60 + i64::from(clock.minute());
        let usual_wall = time_of(&block.at).map(|time| {
            let meal = i64::from(time.hour()) * 60 + i64::from(time.minute());
            match tie.when.as_str() {
                BEFORE => meal - minutes / 60,
                AFTER => meal + i64::from(block.minutes + block.after) + minutes / 60,
                _ => meal,
            }
        })?;
        let date = [(0, Some(own)), (-1440, own.yesterday().ok()), (1440, own.tomorrow().ok())].into_iter().filter_map(|(shift, date)| Some((date?, (usual_wall + shift - wall).abs()))).min_by_key(|(_, away)| *away).map_or(own, |(date, _)| date);
        // « Not today » is a quiet meal; one started by hand is quiet too (its notices are moot), and is there.
        let said_off = self.days.get(date, &key).is_some_and(|c| c.off || (c.quiet && !c.taken));
        let blocks = self.blocks_on(date, zone);
        let there = blocks.iter().find(|k| k.kind == "meal" && k.key == key).filter(|_| !said_off);
        let due = match there {
            Some(meal) if !self.far_early(meal, index, date, zone) => match tie.when.as_str() {
                BEFORE if meal.taken => meal.at,
                BEFORE => meal.at - minutes,
                AFTER => meal.end + minutes,
                _ => meal.at,
            },
            // Its usual time, whatever that day changed: a medicine is taken whether or not the meal is.
            _ => usually(date)?,
        };
        Some(Due { at: due, meal: DoseMeal { id: tie.meal.clone(), key, day: date, name: block.name.clone(), when: tie.when.clone(), minutes: u32::try_from(tie.counted()).unwrap_or(0), off: there.is_none() } })
    }

    /// A day's blocks: as its chain laid them when it is one of the days laid, else from its own changes.
    fn blocks_on(&self, date: Date, zone: &TimeZone) -> std::borrow::Cow<'_, [Kept]> {
        match self.laid.get(&date) {
            Some(blocks) => std::borrow::Cow::Borrowed(blocks),
            None => std::borrow::Cow::Owned(self.needs.blocks_of(date, zone, &self.days, &|_| 0)),
        }
    }

    /// Whether `meal` (the settings' meal `index`, as `date` has it) was
    /// started by hand far before its usual time: nearer to the meal before
    /// it than to its own usual time. The meal before is the settings' meal
    /// of that weekday whose usual time comes last before this one's (for
    /// the first of the day, the last one of the evening before; a day
    /// earlier, where one meal is set), counted from its usual time, or from
    /// when it was itself started by hand that day when that is later: after
    /// a late lunch at 15:30, dinner's dose is not brought forward by a
    /// press at 16:10.
    ///
    /// « I'm eating now » starts the nearest meal not started yet
    /// (`Needs::nearest_meal`): pressed a second time for one lunch, or
    /// after midnight for a late dinner, it starts the next meal hours
    /// early. That press moves the meal, as the person asked; it does not
    /// bring that meal's medicine forward by hours, which would come soon
    /// after the dose of the meal before: the dose stays at the meal's usual time.
    ///
    /// Limits: a press by the meal's own name is bounded the same way (the
    /// day's file does not say how a meal was started); every meal of the
    /// settings counts as a meal before, a small one set between two others
    /// too (nothing tells it from them), while a meal added to one day alone
    /// never does.
    fn far_early(&self, meal: &Kept, index: usize, date: Date, zone: &TimeZone) -> bool {
        if !meal.taken {
            return false;
        }
        let usual_on = |block: &crate::needs::Block, date: Date| time_of(&block.at).and_then(|time| at(date, time, zone));
        let Some(usual) = self.needs.meals.get(index).and_then(|block| usual_on(block, date)) else { return false };
        // Each other meal kept that weekday: its usual time, or when it was started by hand that day if that is later.
        let others = |date: Date, itself: bool| -> Vec<i64> {
            let weekday = date.weekday().to_monday_zero_offset() as usize;
            let blocks = self.blocks_on(date, zone);
            self.needs
                .meals
                .iter()
                .enumerate()
                .filter(|(other, block)| (itself || *other != index) && block.on && block.days[weekday])
                .filter_map(|(other, block)| {
                    let key = format!("meal:{other}");
                    let started = blocks.iter().find(|k| k.kind == "meal" && k.key == key && k.taken).map(|k| k.at);
                    usual_on(block, date).map(|usual| started.map_or(usual, |started| started.max(usual)))
                })
                .collect()
        };
        let before = others(date, false).into_iter().filter(|other| *other < usual).max();
        let before = before.or_else(|| date.yesterday().ok().and_then(|eve| others(eve, true).into_iter().max()));
        before.is_some_and(|before| meal.at < usual - (usual - before) / 2)
    }
}

#[cfg(test)]
#[path = "dosemeals_tests.rs"]
mod tests;
