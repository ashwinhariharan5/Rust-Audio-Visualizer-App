use std::sync::{Arc, Mutex, atomic::AtomicBool};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use audio_app::AudioApp;
use std::sync::mpsc;
use std::thread;
use rustfft::{FftPlanner, num_complex::Complex};

fn main() -> Result<(), Box<dyn std::error::Error>> {

    // Shared data for frequency visualization
    let frequency_data = Arc::new(Mutex::new(vec![0.0; audio_app::BUFFER_SIZE / 2]));
    let recording_buffer = Arc::new(Mutex::new(Vec::new()));
    let is_recording = Arc::new(AtomicBool::new(false));

    // Audio input setup
    let host = cpal::default_host();
    let input_device = host.default_input_device().expect("No microphone found");
    let config = input_device.default_input_config().expect("No input config");
    let sample_rate = config.sample_rate().0;

    // Create channel for sending audio chunks to FFT thread
    let (tx, rx) = mpsc::sync_channel::<Vec<f32>>(100);

    // Clone frequency_data for the FFT thread
    let frequency_data_clone = frequency_data.clone();

    // Spawn FFT thread
    thread::spawn(move || {
        let mut planner = FftPlanner::new();
        let fft = planner.plan_fft_forward(audio_app::BUFFER_SIZE);
        let mut local_buffer: Vec<f32> = Vec::new();
    
        while let Ok(chunk) = rx.recv() {
            local_buffer.extend(chunk); // Add new samples from audio thread to local buffer
            while local_buffer.len() >= audio_app::BUFFER_SIZE {
                // Take BUFFER_SIZE samples and apply Hamming window formula
                let mut complex_buffer: Vec<Complex<f32>> = local_buffer
                    .drain(..audio_app::BUFFER_SIZE) // Take BUFFER_SIZE samples
                    .enumerate() // Convert into an iterator of tuples
                    .map(|(i, x)| { // Apply Hamming window
                        let window = 0.54 - 0.46 * ((2.0 * std::f32::consts::PI * i as f32) / (audio_app::BUFFER_SIZE as f32 - 1.0)).cos();
                        Complex::new(x * window, 0.0)
                    }) 
                    .collect(); // Convert iterator to Vec<Complex<f32>>
    
                // Compute FFT
                fft.process(&mut complex_buffer);
                // Now complex buffer has BUFFER_SIZE bins of FFT magnitudes corresponding to frequencies from 0 to sample_rate/2 Hz
                // But since the fft is symmetrical for real valued signals, we only need the first BUFFER_SIZE/2 bins, corresponding to frequencies from 0 to 24000 Hz
                // Thus the nth bin corresponds the magnitude of the frequency n * (sample_rate/2 / BUFFER_SIZE/2)
    
                // Extract magnitudes (first BUFFER_SIZE/2 bins)
                let magnitudes: Vec<f32> = complex_buffer
                    .iter()
                    .take(audio_app::BUFFER_SIZE / 2)
                    .map(|c| c.norm())
                    .collect();
    
                // Update shared frequency data
                let mut freq_data = frequency_data_clone.lock().unwrap();
                freq_data.copy_from_slice(&magnitudes);
            }
        }
    });

    // Build and play audio input stream
    let stream = audio_app::audio::build_input_stream(
        &input_device,
        &config,
        recording_buffer.clone(),
        is_recording.clone(),
        tx, // Pass sender to audio callback
    )?;
    stream.play()?;

    // Launch GUI
    let options = eframe::NativeOptions::default();
    eframe::run_native(
        "Audio App",
        options,
        Box::new(|cc| {
            Ok(Box::new(AudioApp::new(
                cc,
                frequency_data,
                recording_buffer,
                is_recording,
                sample_rate,
            )))
        }),
    )?;

    Ok(())
}