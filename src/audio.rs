use std::sync::{Arc, Mutex, atomic::{AtomicBool, Ordering}};
use cpal::traits::DeviceTrait;
use cpal::Stream;
use std::sync::mpsc::SyncSender;

pub fn build_input_stream(
    device: &cpal::Device,
    config: &cpal::SupportedStreamConfig,
    recording_buffer: Arc<Mutex<Vec<f32>>>,
    is_recording: Arc<AtomicBool>,
    tx: SyncSender<Vec<f32>>,
) -> Result<Stream, Box<dyn std::error::Error>> {
    let stream_config = config.config();
    // Create a cpal input stream with the specified configuration of the device
    let stream = device.build_input_stream(
        &stream_config,
        // Callback function that is called whenever there is new audio data
        // So we will use the function to send the audio data to the FFT thread
        move |data: &[f32], _: &cpal::InputCallbackInfo| {
            // Send audio data to FFT thread
            if let Err(e) = tx.send(data.to_vec()) {
                eprintln!("Failed to send audio data: {}", e);
            }
            // But only append data to recording_buffer when is_recording is true
            if is_recording.load(Ordering::SeqCst) {
                let mut buffer = recording_buffer.lock().unwrap();
                buffer.extend_from_slice(data);
            }
        },
        |err| eprintln!("Audio error: {}", err),
        None,
    )?;
    Ok(stream)
}