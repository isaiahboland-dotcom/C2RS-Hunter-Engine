//! The Batch build page: the choices, what needs a decision,
//! then each instance's progress and the summary.

use super::*;

impl Launcher {
    pub(in crate::app) fn batch_tab(&mut self, ui: &mut egui::Ui) {
        heading(ui, "Batch build");
        match self.ui.batch.phase {
            Phase::Setup => self.batch_setup(ui),
            Phase::Checking(_) | Phase::Missions => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label("Checking instances...");
                });
                if ui.button("Interrupt").clicked() {
                    self.batch_interrupt();
                }
            }
            Phase::Review => self.batch_review(ui),
            Phase::Run => self.batch_progress(ui),
        }
    }

    fn batch_setup(&mut self, ui: &mut egui::Ui) {
        help(
            ui,
            "Builds the ticked instances one after another, each into its own folder in the \
             save folder. Instances with missing game files are skipped.",
        );
        ui.add_space(6.0);
        self.ui.instances.look(&self.cfg);
        let idle = !self.busy();
        let mode = self.ui.mode;
        let items: Vec<(PathBuf, String, String)> = self
            .ui
            .instances
            .items
            .iter()
            .map(|i| {
                let name = crate::instances::display_name(&i.recipe);
                (i.path.clone(), name, i.shown.clone())
            })
            .collect();
        let b = &mut self.ui.batch;
        panel(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Platform").color(theme::section()));
                for &(platform, label) in Destination::builds(mode) {
                    ui.radio_value(&mut b.platform, Some(platform), label);
                }
            });
        });
        ui.add_space(8.0);
        panel(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label("Save folder:");
                let shown = b
                    .save_to
                    .as_ref()
                    .map_or("not set".to_string(), |p| p.display().to_string());
                ui.label(RichText::new(shown).color(theme::path()));
                if ui.button("Browse...").clicked() {
                    if let Some(p) = crate::pick::FileDialog::new().pick_folder() {
                        b.save_to = Some(p);
                    }
                }
            });
        });
        ui.add_space(8.0);
        panel(ui, |ui| {
            ui.horizontal(|ui| {
                if ui.button("Select all").clicked() {
                    b.ticked = items.iter().map(|(p, _, _)| p.clone()).collect();
                }
                if ui.button("Clear").clicked() {
                    b.ticked.clear();
                }
            });
            if items.is_empty() {
                help(ui, "No instances yet.");
            }
            for (path, name, shown) in &items {
                let mut on = b.ticked.contains(path);
                ui.horizontal(|ui| {
                    if ui.checkbox(&mut on, name).changed() {
                        if on {
                            b.ticked.insert(path.clone());
                        } else {
                            b.ticked.remove(path);
                        }
                    }
                    ui.label(RichText::new(shown).color(theme::dim()));
                });
            }
        });
        ui.add_space(12.0);
        let ticked = items.iter().any(|(p, _, _)| b.ticked.contains(p));
        let saved = b.save_to.is_some();
        let ready = idle && b.platform.is_some() && ticked && saved;
        if big_button(ui, "Build selected", ready) {
            self.batch_start();
        } else if !idle {
            help(ui, "Wait for the current operation to finish.");
        } else if !saved {
            help(ui, "Choose the save folder first.");
        } else if !ready {
            help(ui, "Pick a platform and at least one instance.");
        }
    }

    fn batch_review(&mut self, ui: &mut egui::Ui) {
        help(ui, "Check these before building.");
        ui.add_space(6.0);
        let b = &mut self.ui.batch;
        if b.can_rebuild() {
            let mut rebuild = b.rebuild;
            if ui.checkbox(&mut rebuild, "Rebuild app first").changed() {
                b.set_rebuild(rebuild);
            }
            help(
                ui,
                "The app is older than its source. Rebuilding takes a few minutes.",
            );
            ui.add_space(6.0);
        }
        panel(ui, |ui| {
            for (i, e) in b.entries.iter().enumerate() {
                ui.horizontal_wrapped(|ui| match e.question(b.rebuild) {
                    Some(why) => {
                        ui.label(RichText::new(&e.name).color(theme::text()));
                        ui.label(RichText::new(format!("Needs a yes: {why}")).color(theme::gold()));
                        if ui.button("Build anyway").clicked() {
                            b.asking = Some(i);
                        }
                    }
                    None => entry_row(ui, &e.name, &e.state),
                });
            }
        });
        ui.add_space(12.0);
        let ready = b.ready();
        let idle = !self.busy();
        let mut go = false;
        let mut back = false;
        ui.horizontal(|ui| {
            let label = if ready == 0 {
                "Finish".to_string()
            } else {
                format!("Build {ready}")
            };
            go = big_button(ui, &label, idle);
            back = ui.button("Cancel").clicked();
        });
        if go {
            self.batch_run();
        } else if back {
            self.ui.batch.phase = Phase::Setup;
            self.ui.batch.entries.clear();
            self.ui.batch.asking = None;
        }
        self.batch_ask(ui.ctx());
    }

    /// The question before an instance is built anyway.
    fn batch_ask(&mut self, ctx: &egui::Context) {
        let Some(i) = self.ui.batch.asking else {
            return;
        };
        let rebuild = self.ui.batch.rebuild;
        let Some((name, why)) = self
            .ui
            .batch
            .entries
            .get(i)
            .and_then(|e| Some((e.name.clone(), e.question(rebuild)?)))
        else {
            self.ui.batch.asking = None;
            return;
        };
        let mut answer = None;
        egui::Modal::new(egui::Id::unique("batch-anyway-modal")).show(ctx, |ui| {
            ui.set_width(440.0);
            ui.label(
                RichText::new(format!("Build {name} anyway?"))
                    .color(theme::sand())
                    .strong(),
            );
            help(ui, &why);
            help(ui, "Only for this batch.");
            ui.horizontal(|ui| {
                if ui.button("Build anyway").clicked() {
                    answer = Some(true);
                }
                if ui.button("Cancel").clicked() {
                    answer = Some(false);
                }
            });
        });
        if let Some(yes) = answer {
            self.ui.batch.asking = None;
            if yes {
                self.ui.batch.allow(i);
            }
        }
    }

    fn batch_progress(&mut self, ui: &mut egui::Ui) {
        let busy = self.busy();
        let b = &self.ui.batch;
        let (states, step, log) = {
            let p = lock(&b.progress);
            (p.states.clone(), p.step.clone(), p.log.clone())
        };
        let done = log.is_some() || !busy;
        let stopping = b.stop.load(Ordering::Relaxed);
        if done {
            let count = |f: fn(&State) -> bool| states.iter().filter(|s| f(s)).count();
            ui.label(
                RichText::new(format!(
                    "Done: {} built, {} failed, {} skipped, {} interrupted, {} not run",
                    count(|s| *s == State::Built),
                    count(State::failed),
                    count(|s| matches!(s, State::Skipped(_))),
                    count(|s| *s == State::Interrupted),
                    count(|s| *s == State::NotRun),
                ))
                .color(theme::sand()),
            );
        } else if !step.is_empty() {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(step);
            });
        }
        ui.add_space(6.0);
        panel(ui, |ui| {
            for (e, state) in b.entries.iter().zip(&states) {
                ui.horizontal_wrapped(|ui| entry_row(ui, &e.name, state));
                let built = matches!(state, State::Built | State::Interrupted);
                if let Some(o) = e.output.as_ref().filter(|_| done && built) {
                    ui.label(RichText::new(o.display().to_string()).color(theme::path()));
                }
            }
        });
        ui.add_space(12.0);
        if !done {
            let label = if stopping {
                "Stopping after this step..."
            } else {
                "Interrupt"
            };
            let button = ui.add_enabled(!stopping, egui::Button::new(label));
            if button.on_hover_text("Stop after this step").clicked() {
                self.batch_interrupt();
            }
            return;
        }
        match log {
            Some(Ok(file)) => help(ui, &format!("Log: `{}`", file.display())),
            Some(Err(e)) => {
                ui.label(RichText::new(format!("Log not saved: {e}")).color(theme::red()));
            }
            None => help(ui, "The batch stopped early. See the job log."),
        }
        if ui.button("New batch").clicked() {
            self.ui.batch.phase = Phase::Setup;
            self.ui.batch.entries.clear();
        }
    }
}

fn entry_row(ui: &mut egui::Ui, name: &str, state: &State) {
    let color = match state {
        State::Failed(_) | State::NotBuilt(_) => theme::red(),
        State::Built => theme::green(),
        State::Building => theme::gold(),
        _ => theme::dim(),
    };
    ui.label(RichText::new(name).color(theme::text()));
    ui.label(RichText::new(state.words()).color(color));
}
