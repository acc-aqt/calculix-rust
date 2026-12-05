//! Everything that carries over from step to step (ccx boundarys.f, cloads.f, dloads.f,
//! nodeprints.f, elprints.f, noelfiles.f, CalculiX.c): loads and boundaries with OP=NEW/MOD
//! and amplitudes, FIXED declarations, print and file requests, and the total time.
//! Card readers parse fields and hand their definitions over; a Step comes out at its end.

use std::collections::BTreeMap;

use super::loads::{Amplitude, Amplitudes, BodyLoadSlots, LoadDatabase};
use super::{Diagnostic, DiagnosticLog};
use crate::model::{
    Dof, ElementId, ElementPrint, FileRequests, NodeId, NodeOutput, NodePrint, PrintRequest, Step,
};

/// `OP=` of a load or boundary card.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Op {
    /// Removes what earlier steps defined; honoured only on the first card of its kind in a
    /// step.
    New,
    Mod,
}

/// The definitions of one load or boundary card, by card kind.
pub enum Definitions {
    /// `*BOUNDARY`; `fixed` (`FIXED`): the DOFs keep the displacement at the end of the
    /// previous step, and the values are ignored.
    Boundaries {
        values: Vec<((NodeId, Dof), f64)>,
        fixed: bool,
    },
    /// `*CLOAD`.
    ConcentratedLoads(Vec<((NodeId, Dof), f64)>),
    /// `*DLOAD`: face pressures per (element, 1-based face) and gravity loads.
    DistributedLoads {
        pressures: Vec<((ElementId, usize), f64)>,
        gravity: Vec<Gravity>,
    },
}

/// One `*DLOAD GRAV` line.
pub struct Gravity {
    /// The target as written: element set name or element number.
    pub target: String,
    pub direction: [f64; 3],
    pub elements: Vec<ElementId>,
    pub magnitude: f64,
}

/// The requests of one print or file card, by card kind.
pub enum Request {
    NodePrint(Vec<NodePrint>),
    ElementPrint(Vec<ElementPrint>),
    /// `*NODE FILE` labels; `local`: `GLOBAL=NO`.
    NodeFile {
        labels: Vec<NodeOutput>,
        local: bool,
    },
    ElementFile(Vec<ElementFileLabel>),
}

/// A `*EL FILE` label.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ElementFileLabel {
    /// `S`, which also turns on the stress error estimate.
    Stress,
    /// `E`.
    Strain,
    /// `ERR`.
    StressError,
    /// `NOE`: turns the stress error estimate off.
    NoStressError,
}

/// Why the step history refused a card.
#[derive(Debug, PartialEq)]
pub enum HistoryError {
    /// The card is only allowed inside a step.
    NoOpenStep,
    /// Any other reason, as the message to report at the card.
    Card(String),
}

/// A card kind for the rule "only the first card of its kind in a step honours OP=NEW or
/// replaces the requests of earlier steps".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CardKind {
    Boundary,
    ConcentratedLoad,
    DistributedLoad,
    NodePrint,
    ElementPrint,
    NodeFile,
    ElementFile,
}

#[derive(Default)]
pub struct StepHistory {
    amplitudes: Amplitudes,
    /// Loads and boundaries as currently defined.
    loads: LoadDatabase,
    body_load_slots: BodyLoadSlots,
    /// `*BOUNDARY,FIXED` DOFs currently defined, with the number of steps finished when they
    /// were defined: their value is the displacement at the end of that step (0: zero).
    fixed_boundaries: BTreeMap<(NodeId, Dof), usize>,
    /// Print requests in input order (ccx keeps node and element requests in one list).
    prints: Vec<PrintRequest>,
    files: FileRequests,
    /// Sum of the periods of the finished steps.
    total_time: f64,
    finished_steps: usize,
    /// The card kinds seen since the last `*STEP` (before the first one: in the model part).
    kinds_seen: Vec<CardKind>,
    open_step: Option<OpenStep>,
    diagnostics: DiagnosticLog,
}

struct OpenStep {
    time_period: f64,
    has_procedure: bool,
}

impl StepHistory {
    pub fn new(diagnostics: DiagnosticLog) -> Self {
        StepHistory {
            diagnostics,
            ..StepHistory::default()
        }
    }

    pub fn define_amplitude(&mut self, name: String, amplitude: Amplitude) -> Result<(), String> {
        if self.amplitudes.contains_key(&name) {
            return Err(format!("amplitude {name} is defined twice"));
        }
        self.amplitudes.insert(name, amplitude);
        Ok(())
    }

    pub fn has_amplitude(&self, name: &str) -> bool {
        self.amplitudes.contains_key(name)
    }

    pub fn is_step_open(&self) -> bool {
        self.open_step.is_some()
    }

    pub fn begin_step(&mut self) -> Result<(), String> {
        if self.open_step.is_some() {
            return Err("*STEP inside an open step (missing *END STEP)".into());
        }
        self.loads.begin_step();
        self.kinds_seen.clear();
        self.open_step = Some(OpenStep {
            time_period: 1.0,
            has_procedure: false,
        });
        Ok(())
    }

    /// `*STATIC` with its step time period (`None` or non-positive: the default 1).
    pub fn static_procedure(&mut self, time_period: Option<f64>) -> Result<(), HistoryError> {
        let open = self.open_step.as_mut().ok_or(HistoryError::NoOpenStep)?;
        if let Some(period) = time_period.filter(|&p| p > 0.0) {
            open.time_period = period;
        }
        open.has_procedure = true;
        Ok(())
    }

    /// Applies one load or boundary card. Only `*BOUNDARY` is allowed outside a step.
    pub fn apply(
        &mut self,
        op: Op,
        amplitude: Option<String>,
        definitions: Definitions,
    ) -> Result<(), HistoryError> {
        let (kind, keyword) = match definitions {
            Definitions::Boundaries { .. } => (CardKind::Boundary, "*BOUNDARY"),
            Definitions::ConcentratedLoads(_) => (CardKind::ConcentratedLoad, "*CLOAD"),
            Definitions::DistributedLoads { .. } => {
                (CardKind::DistributedLoad, "*DLOAD or *DSLOAD")
            }
        };
        if kind != CardKind::Boundary && self.open_step.is_none() {
            return Err(HistoryError::NoOpenStep);
        }
        let clear = self.first_of_kind(kind) && op == Op::New;
        if op == Op::New && !clear {
            self.op_new_ignored(keyword);
        }
        let card_error = HistoryError::Card;
        let loads = &mut self.loads;
        match definitions {
            Definitions::Boundaries { values, fixed } => {
                if clear {
                    loads.boundaries.clear();
                    self.fixed_boundaries.clear();
                }
                for (key, value) in values {
                    loads
                        .boundaries
                        .define(key, value, amplitude.clone())
                        .map_err(card_error)?;
                    if fixed {
                        self.fixed_boundaries.insert(key, self.finished_steps);
                    } else {
                        self.fixed_boundaries.remove(&key);
                    }
                }
            }
            Definitions::ConcentratedLoads(values) => {
                if clear {
                    loads.concentrated_loads.clear();
                }
                for (key, value) in values {
                    loads
                        .concentrated_loads
                        .define(key, value, amplitude.clone())
                        .map_err(card_error)?;
                }
            }
            Definitions::DistributedLoads { pressures, gravity } => {
                // OP=NEW on *DLOAD removes pressures and body loads alike (ccx dloads.f).
                if clear {
                    loads.pressures.clear();
                    loads.gravity.clear();
                }
                for (key, value) in pressures {
                    loads
                        .pressures
                        .define(key, value, amplitude.clone())
                        .map_err(card_error)?;
                }
                for g in gravity {
                    let slot = self
                        .body_load_slots
                        .slot(&g.target, g.direction, g.elements);
                    loads
                        .gravity
                        .define(slot, g.magnitude, amplitude.clone())
                        .map_err(card_error)?;
                }
            }
        }
        Ok(())
    }

    /// Adds the requests of one print or file card. The first card of its kind in a step
    /// replaces the requests of that kind from earlier steps; otherwise they carry over.
    pub fn add_request(&mut self, request: Request) -> Result<(), HistoryError> {
        if self.open_step.is_none() {
            return Err(HistoryError::NoOpenStep);
        }
        match request {
            Request::NodePrint(prints) => {
                if self.first_of_kind(CardKind::NodePrint) {
                    self.prints.retain(|p| !matches!(p, PrintRequest::Node(_)));
                }
                self.prints
                    .extend(prints.into_iter().map(PrintRequest::Node));
            }
            Request::ElementPrint(prints) => {
                if self.first_of_kind(CardKind::ElementPrint) {
                    self.prints
                        .retain(|p| !matches!(p, PrintRequest::Element(_)));
                }
                self.prints
                    .extend(prints.into_iter().map(PrintRequest::Element));
            }
            Request::NodeFile { labels, local } => {
                if self.first_of_kind(CardKind::NodeFile) {
                    self.files.displacement = false;
                    self.files.reaction_force = false;
                }
                let files = &mut self.files;
                for label in labels {
                    match label {
                        NodeOutput::Displacement => {
                            files.displacement = true;
                            files.displacement_local = local;
                        }
                        NodeOutput::ReactionForce => {
                            files.reaction_force = true;
                            files.reaction_force_local = local;
                        }
                    }
                }
            }
            Request::ElementFile(labels) => {
                if self.first_of_kind(CardKind::ElementFile) {
                    self.files.stress = false;
                    self.files.strain = false;
                    self.files.stress_error = false;
                }
                let files = &mut self.files;
                for label in labels {
                    match label {
                        ElementFileLabel::Stress => {
                            files.stress = true;
                            files.stress_error = true;
                        }
                        ElementFileLabel::Strain => files.strain = true,
                        ElementFileLabel::StressError => files.stress_error = true,
                        ElementFileLabel::NoStressError => files.stress_error = false,
                    }
                }
            }
        }
        Ok(())
    }

    /// Closes the open step and returns it, with every load and boundary at its end-of-step
    /// value.
    pub fn end_step(&mut self) -> Result<Step, String> {
        let open = self.open_step.take().ok_or("*END STEP without *STEP")?;
        if !open.has_procedure {
            return Err("step has no procedure (only *STATIC is supported)".into());
        }
        let step_time = open.time_period;
        let end_time = self.total_time + step_time;
        let loads = &self.loads;
        let amplitudes = &self.amplitudes;
        let step = Step {
            time_period: step_time,
            prescribed_displacements: loads
                .boundaries
                .values_at_step_end(amplitudes, step_time, end_time),
            fixed_displacements: self.fixed_boundaries.clone(),
            concentrated_loads: loads
                .concentrated_loads
                .values_at_step_end(amplitudes, step_time, end_time),
            pressures: loads
                .pressures
                .values_at_step_end(amplitudes, step_time, end_time),
            gravity: self.body_load_slots.accelerations(
                &loads
                    .gravity
                    .values_at_step_end(amplitudes, step_time, end_time),
            ),
            prints: self.prints.clone(),
            files: self.files,
        };
        self.loads.freeze_step_amplitudes(amplitudes, step_time);
        self.total_time = end_time;
        self.finished_steps += 1;
        Ok(step)
    }

    /// Records a card of `kind`; true if it is the first one since the last `*STEP`.
    fn first_of_kind(&mut self, kind: CardKind) -> bool {
        if self.kinds_seen.contains(&kind) {
            return false;
        }
        self.kinds_seen.push(kind);
        true
    }

    /// ccx honours OP=NEW only on the first card of its kind in a step and says so.
    fn op_new_ignored(&self, keyword: &str) {
        self.diagnostics.borrow_mut().push(Diagnostic::Info(format!(
            " *INFO reading {keyword}: OP=NEW only makes sense\n       on the first {keyword} card \
             within a step.\n       No further action is taken.\n"
        )));
    }
}
