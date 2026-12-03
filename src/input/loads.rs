//! The load/BC database that carries over from step to step, with ccx's OP=NEW/MOD rules
//! and static amplitude scaling (boundarys.f, cloads.f, dloads.f, tempload.f, CalculiX.c).

use std::collections::{BTreeMap, HashMap};

use crate::model::{Dof, ElementId, NodeId};

/// `*AMPLITUDE`: piecewise linear in time, constant beyond the first and last points.
#[derive(Debug, Clone)]
pub struct Amplitude {
    pub points: Vec<(f64, f64)>,
    /// `TIME=TOTAL TIME`: evaluated at the total time instead of the step time.
    pub total_time: bool,
}

impl Amplitude {
    pub fn value_at(&self, time: f64) -> f64 {
        let (first, last) = (self.points[0], self.points[self.points.len() - 1]);
        if time <= first.0 {
            return first.1;
        }
        if time >= last.0 {
            return last.1;
        }
        let i = self
            .points
            .iter()
            .position(|p| p.0 > time)
            .expect("inside range");
        let ((t0, a0), (t1, a1)) = (self.points[i - 1], self.points[i]);
        a0 + (a1 - a0) * (time - t0) / (t1 - t0)
    }
}

pub type Amplitudes = HashMap<String, Amplitude>;

/// What a repeated definition of an existing key does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Repeat {
    /// `*BOUNDARY`: the new value replaces the old one.
    Replace,
    /// `*CLOAD`/`*DLOAD`: within one step values add up; in a later step the first
    /// definition replaces the old value.
    AddWithinStep,
}

#[derive(Debug, Clone)]
struct Entry {
    value: f64,
    amplitude: Option<String>,
    defined_in_step: bool,
}

/// One kind of load or BC, keyed by e.g. (node, dof).
#[derive(Debug, Clone)]
pub struct LoadTable<K> {
    entries: BTreeMap<K, Entry>,
    repeat: Repeat,
    card_seen_in_step: bool,
}

impl<K: Ord + Copy> LoadTable<K> {
    pub fn new(repeat: Repeat) -> Self {
        LoadTable {
            entries: BTreeMap::new(),
            repeat,
            card_seen_in_step: false,
        }
    }

    pub fn begin_step(&mut self) {
        self.card_seen_in_step = false;
        for entry in self.entries.values_mut() {
            entry.defined_in_step = false;
        }
    }

    /// Registers a card of this kind; true if it is the first one of the current step,
    /// the only card on which ccx honours `OP=NEW`.
    pub fn register_card(&mut self) -> bool {
        !std::mem::replace(&mut self.card_seen_in_step, true)
    }

    /// `OP=NEW`. ccx removes SPCs but only zeroes loads; a zeroed load behaves exactly like
    /// a removed one (the next definition replaces it), so both are removed here.
    pub fn clear(&mut self) {
        self.entries.clear();
    }

    pub fn define(&mut self, key: K, value: f64, amplitude: Option<String>) -> Result<(), String> {
        match self.entries.get_mut(&key) {
            Some(entry) if self.repeat == Repeat::AddWithinStep && entry.defined_in_step => {
                if entry.amplitude != amplitude {
                    return Err("a load given twice in one step must use the same amplitude".into());
                }
                entry.value += value;
            }
            _ => {
                self.entries.insert(
                    key,
                    Entry {
                        value,
                        amplitude,
                        defined_in_step: true,
                    },
                );
            }
        }
        Ok(())
    }

    /// Values at the end of a step of length `step_time` ending at `total_time`.
    pub fn values_at_step_end(
        &self,
        amplitudes: &Amplitudes,
        step_time: f64,
        total_time: f64,
    ) -> BTreeMap<K, f64> {
        self.entries
            .iter()
            .map(|(key, entry)| (*key, scaled(entry, amplitudes, step_time, total_time)))
            .collect()
    }

    /// End of step (CalculiX.c): step-time amplitudes are dropped and their values frozen at
    /// the end-of-step value; total-time amplitudes stay attached.
    pub fn freeze_step_amplitudes(&mut self, amplitudes: &Amplitudes, step_time: f64) {
        for entry in self.entries.values_mut() {
            if let Some(name) = &entry.amplitude
                && !amplitudes[name].total_time
            {
                entry.value *= amplitudes[name].value_at(step_time);
                entry.amplitude = None;
            }
        }
    }
}

fn scaled(entry: &Entry, amplitudes: &Amplitudes, step_time: f64, total_time: f64) -> f64 {
    match &entry.amplitude {
        None => entry.value,
        Some(name) => {
            let amplitude = &amplitudes[name];
            let time = if amplitude.total_time {
                total_time
            } else {
                step_time
            };
            entry.value * amplitude.value_at(time)
        }
    }
}

/// Every load/BC table of the deck. A new load kind (e.g. `*DLOAD`) adds a table here and
/// to `begin_step`/`freeze_step_amplitudes`.
#[derive(Debug, Clone)]
pub struct LoadDatabase {
    pub boundaries: LoadTable<(NodeId, Dof)>,
    pub concentrated_loads: LoadTable<(NodeId, Dof)>,
    /// `*DLOAD Pn` per (element, 1-based face).
    pub pressures: LoadTable<(ElementId, usize)>,
    /// `*DLOAD GRAV` magnitude per body-load slot (see `BodyLoadSlots`).
    pub gravity: LoadTable<usize>,
}

impl Default for LoadDatabase {
    fn default() -> Self {
        LoadDatabase {
            boundaries: LoadTable::new(Repeat::Replace),
            concentrated_loads: LoadTable::new(Repeat::AddWithinStep),
            pressures: LoadTable::new(Repeat::AddWithinStep),
            gravity: LoadTable::new(Repeat::AddWithinStep),
        }
    }
}

impl LoadDatabase {
    pub fn begin_step(&mut self) {
        self.boundaries.begin_step();
        self.concentrated_loads.begin_step();
        self.pressures.begin_step();
        self.gravity.begin_step();
    }

    pub fn freeze_step_amplitudes(&mut self, amplitudes: &Amplitudes, step_time: f64) {
        self.boundaries
            .freeze_step_amplitudes(amplitudes, step_time);
        self.concentrated_loads
            .freeze_step_amplitudes(amplitudes, step_time);
        self.pressures.freeze_step_amplitudes(amplitudes, step_time);
        self.gravity.freeze_step_amplitudes(amplitudes, step_time);
    }
}

/// A gravity load is identified, as in ccx bodyadd.f, by its target as written (element set
/// name or element number) and its unit direction: a repeat with the same target and
/// direction adds to (or, in a later step, replaces) the magnitude; another direction is a
/// separate load.
#[derive(Debug, Default)]
pub struct BodyLoadSlots {
    slots: Vec<BodyLoadSlot>,
}

#[derive(Debug)]
struct BodyLoadSlot {
    target: String,
    direction: [f64; 3],
    elements: Vec<ElementId>,
}

impl BodyLoadSlots {
    /// Index of the slot for this target and unit direction, created if new.
    pub fn slot(
        &mut self,
        target: &str,
        direction: [f64; 3],
        mut elements: Vec<ElementId>,
    ) -> usize {
        // ccx tests set membership per element, so a duplicate set entry counts once.
        elements.sort_unstable();
        elements.dedup();
        let same_direction = |d: [f64; 3]| {
            let dot: f64 = d.iter().zip(direction).map(|(a, b)| a * b).sum();
            (dot - 1.0).abs() <= 1e-10
        };
        if let Some(index) = self
            .slots
            .iter()
            .position(|s| s.target == target && same_direction(s.direction))
        {
            return index;
        }
        self.slots.push(BodyLoadSlot {
            target: target.to_string(),
            direction,
            elements,
        });
        self.slots.len() - 1
    }

    /// Acceleration vector per element from the magnitude of each slot.
    pub fn accelerations(
        &self,
        magnitudes: &BTreeMap<usize, f64>,
    ) -> BTreeMap<ElementId, [f64; 3]> {
        let mut result = BTreeMap::new();
        for (&index, &magnitude) in magnitudes {
            let slot = &self.slots[index];
            for &id in &slot.elements {
                let total: &mut [f64; 3] = result.entry(id).or_insert([0.0; 3]);
                for (t, d) in total.iter_mut().zip(slot.direction) {
                    *t += magnitude * d;
                }
            }
        }
        result
    }
}
