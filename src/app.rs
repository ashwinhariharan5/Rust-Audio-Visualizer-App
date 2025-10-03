use std::sync::{Arc, Mutex, atomic::{AtomicBool, Ordering}};
use egui::{CentralPanel, SidePanel};
use egui_plot::{Plot, Line, PlotPoints};
use egui_plot::{PlotBounds, log_grid_spacer, uniform_grid_spacer};
use egui::{Vec2b};
use std::thread;
use crate::{file_manager, playback, editor};

// Represents a single recording
#[derive(Clone)]
struct Recording {
    file_name: String,
}

// Main application struct, stores the state of the app
pub struct AudioApp {
    recordings: Vec<Recording>,
    frequency_data: Arc<Mutex<Vec<f32>>>,
    recording_buffer: Arc<Mutex<Vec<f32>>>,
    is_recording: Arc<AtomicBool>,
    save_popup: Option<(Vec<f32>, String)>,
    edit_popup: Option<(String, f32, f32, String)>,
    show_frequencies: bool,
    sample_rate: u32,
}

impl AudioApp {
    pub fn new(
        _cc: &eframe::CreationContext<'_>,
        frequency_data: Arc<Mutex<Vec<f32>>>,
        recording_buffer: Arc<Mutex<Vec<f32>>>,
        is_recording: Arc<AtomicBool>,
        sample_rate: u32,
    ) -> Self {
        Self {
            recordings: Vec::new(),
            frequency_data,
            recording_buffer,
            is_recording,
            sample_rate,
            save_popup: None,
            edit_popup: None,
            show_frequencies: true,
        }
    }
}

impl eframe::App for AudioApp {
    // This function is called every frame to update the app's state and redraw the UI
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // This just creates a vector of Recordings using the Result<Vec<String>> returned by list_recordings from file_manager.rs
        self.recordings = file_manager::list_recordings().unwrap_or_else(|_| Vec::new())
            .into_iter()
            .map(|file_name| Recording { file_name })
            .collect();

        // The left side panel will be used for the frequency graph that is updated in real time
        SidePanel::left("left_panel").show(ctx, |ui| {
            // Text for the button under the graph
            let button_text = if self.show_frequencies {
                "Hide Frequencies"
            } else {
                "Show Frequencies"
            };
            
            // Button that changes the state of is_recording to true when pressed.
            if ui.button("Record").clicked() {
                self.is_recording.store(true, Ordering::SeqCst);
            }

            if ui.button("Stop").clicked() && self.is_recording.load(Ordering::SeqCst) { // If recording and stop is clicked
                self.is_recording.store(false, Ordering::SeqCst); // is_recording is set to false
                let buffer = std::mem::take(&mut *self.recording_buffer.lock().unwrap()); // Take the buffer from the recording_buffer
                self.save_popup = Some((buffer, String::new())); // Show the save popup so the user can name and save the recording
            }

            // Frequency plot, ensures that each bin corresponds to the correct frequency according to the sample rate and fft size
            Plot::new("Frequency Plot")
                .view_aspect(2.0)
                .auto_bounds(Vec2b { x: false, y: false })  // Disable auto-bounds for both axes to fix them
                .x_grid_spacer(log_grid_spacer(10i64))  // Log grid
                .y_grid_spacer(uniform_grid_spacer(|_| [20.0, 10.0, 5.0]))  // Linear y-grid every 20 dB, with subdivisions
                .x_axis_formatter(|mark, _range| {
                    if mark.value > 0.0 {
                        format!("{:.0}", 10f64.powf(mark.value))  // Show actual freq (eg. 100 for log10(100)=2)
                    } else {
                        "0".to_string()
                    }
                })
                .x_axis_label("Frequency (Hz)")
                .y_axis_label("Magnitude (dB, relative to peak)")
                .show(ui, |plot_ui| {
                    if self.show_frequencies {
                        let freq_data = self.frequency_data.lock().unwrap();
                        let sample_rate = self.sample_rate as f32;
                        let fft_size = crate::BUFFER_SIZE as f32;
                        let resolution = sample_rate / fft_size;  // Hz per bin
                        let nyquist = sample_rate / 2.0;

                        // Find max magnitude for relative dB scaling
                        let max_mag = freq_data.iter().fold(0.0f32, |m, &v| m.max(v)).max(1e-10);  // Avoid division by zero if there's no sound

                        let points: PlotPoints<'_> = freq_data.iter().enumerate()
                            .skip(1)  // Skip i=0 as it's often noisy
                            .map(|(i, &val)| {
                                let frequency = i as f32 * resolution;
                                let log_freq = (frequency.max(1.0)).log10() as f64;  // Min 1 Hz to avoid log<=0
                                let db = 20.0 * ((val / max_mag).max(1e-10)).log10() as f64;  // Relative dB, floor at tiny value
                                [log_freq, db]
                            })
                            .collect();

                        // Set fixed bounds
                        let log_min = (resolution.max(1.0)).log10() as f64;
                        let log_max = (nyquist.max(1.0)).log10() as f64;
                        let db_min = -120.0;
                        let db_max = 0.0;
                        plot_ui.set_plot_bounds(PlotBounds::from_min_max([log_min, db_min], [log_max, db_max]));

                        plot_ui.line(Line::new("Frequency Data", points));
                    }
                });
            // Button to toggle the visibility of the frequency graph
            if ui.button(button_text).clicked() {
                self.show_frequencies = !self.show_frequencies;
            }
        });

        // Central panel is where the recordings are displayed
        CentralPanel::default().show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                let mut to_delete: Option<usize> = None;
                for (i, recording) in self.recordings.iter().enumerate() {
                    ui.horizontal(|ui| {
                        ui.label(&recording.file_name);
                        if ui.button("Play").clicked() {
                            let file_name = recording.file_name.clone();
                            // If the play button is clicked, spawn a new thread to play the recording using play_wav in playback.rs
                            thread::spawn(move || {
                                if let Err(e) = playback::play_wav(&file_name) {
                                    eprintln!("Playback error: {}", e);
                                }
                            });
                        }
                        if ui.button("Edit").clicked() {
                            self.edit_popup = Some((recording.file_name.clone(), 0.0, 0.0, String::new()));
                        }
                        if ui.button("Delete").clicked() {
                            to_delete = Some(i);
                        }
                    });
                }
                if let Some(i) = to_delete {
                    let recording = &self.recordings[i];
                    if let Err(e) = file_manager::delete_recording(&recording.file_name) {
                        eprintln!("Delete error: {}", e);
                    }
                    self.recordings = file_manager::list_recordings().unwrap_or_else(|_| Vec::new())
                        .into_iter()
                        .map(|file_name| Recording { file_name })
                        .collect();
                }
            });
        });

        let mut save_clicked = false;
        let mut discard_clicked = false;
        if let Some((_buffer, name)) = &mut self.save_popup {
            let mut name_clone = name.clone();
            egui::Window::new("Save Recording").show(ctx, |ui| {
                ui.text_edit_singleline(&mut name_clone);
                if ui.button("Save").clicked() {
                    save_clicked = true;
                }
                if ui.button("Discard").clicked() {
                    discard_clicked = true;
                }
            });
            *name = name_clone;
        }
        if save_clicked {
            if let Some((buffer, name)) = self.save_popup.take() {
                if !name.is_empty() {
                    if let Err(e) = file_manager::save_wav(&name, &buffer, self.sample_rate) {
                        eprintln!("Save error: {}", e);
                    } else {
                        self.recordings = file_manager::list_recordings().unwrap_or_else(|_| Vec::new())
                            .into_iter()
                            .map(|file_name| Recording { file_name })
                            .collect();
                    }
                }
            }
        } else if discard_clicked {
            self.save_popup = None;
        }

        let mut cancel_clicked = false;
        let mut confirm_clicked = false;
        if let Some((_file_name, start_freq, end_freq, new_name)) = &mut self.edit_popup {
            let mut new_name_clone = new_name.clone();
            let mut start_freq_clone = *start_freq;
            let mut end_freq_clone = *end_freq;
            egui::Window::new("Edit Recording").show(ctx, |ui| {
                ui.text_edit_singleline(&mut new_name_clone);
                ui.label("Start Frequency (Hz):");
                ui.add(egui::DragValue::new(&mut start_freq_clone).speed(10.0));
                ui.label("End Frequency (Hz):");
                ui.add(egui::DragValue::new(&mut end_freq_clone).speed(10.0));
                if ui.button("Confirm").clicked() {
                    confirm_clicked = true;
                }
                if ui.button("Cancel").clicked() {
                    cancel_clicked = true;
                }
            });
            *new_name = new_name_clone;
            *start_freq = start_freq_clone;
            *end_freq = end_freq_clone;
        }
        if confirm_clicked {
            if let Some((file_name, start_freq, end_freq, new_name)) = self.edit_popup.take() {
                let sample_rate = self.sample_rate;
                thread::spawn(move || {
                    if let Err(e) = editor::edit_wav(&file_name, start_freq, end_freq, &new_name, sample_rate) {
                        eprintln!("Edit error: {}", e);
                    }
                });
                self.recordings = file_manager::list_recordings().unwrap_or_else(|_| Vec::new())
                    .into_iter()
                    .map(|file_name| Recording { file_name })
                    .collect();
            }
        } else if cancel_clicked {
            self.edit_popup = None;
        }

        ctx.request_repaint();
    }
}