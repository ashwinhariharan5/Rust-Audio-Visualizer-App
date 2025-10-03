# Audio App

A desktop application built in Rust for recording audio from your microphone, visualizing real-time frequency spectra, managing recordings (save, list, play, delete), and editing WAV files by removing specific frequency bands.

The app is designed for simplicity and performance, handling audio streams without blocking the UI. It processes mono audio at the device's default sample rate and stores recordings as 32-bit float WAV files in a local recordings directory.

## Features

- **Real-time Frequency Visualization**: Displays a live spectrum plot (logarithmic frequency axis with relative dB magnitudes) using FFT on incoming microphone data.
- **Audio Recording**: Start/stop recording with a button; saves chunks to a buffer and prompts for a file name on stop.
- **Recording Management**: Lists saved WAV files, with options to play, edit, or delete them directly from the GUI.
- **Playback**: Plays selected recordings through the default output device.
- **Frequency Editing**: Removes user-specified frequency bands from recordings using Short-Time Fourier Transform (STFT) with overlap-add to minimize artifacts, saving the result as a new WAV file.
- **Responsive GUI**: Built with egui for a clean, interactive interface with popups for saving/editing.

## Technologies Used

- **eframe (via eframe_template)**: For the native GUI framework and windowing, integrated with egui for rendering and egui_plot for the frequency spectrum visualization.
- **RustFFT**: For computing Fast Fourier Transforms (FFT) and Inverse FFTs, enabling time-to-frequency domain conversions.
- **cpal**: For low-level, cross-platform audio input (microphone) and output (speakers) streams.
- **hound**: For reading and writing WAV files, handling sample data serialization.
- **Other standard Rust libraries**: std::sync (Arc, Mutex, AtomicBool, mpsc) for thread-safe shared state and communication; std::thread for spawning non-blocking operations.

## Architecture

The application leverages Rust's concurrency features to ensure smooth, non-blocking operation. Key components include:

### Thread Management:

- **Main Thread**: Initializes shared state (e.g., frequency data buffer, recording buffer, atomic flags) and launches the GUI via eframe. It also sets up the audio input stream and spawns the FFT processing thread.
- **Audio Input Stream (cpal-managed Thread)**: Continuously captures microphone data using cpal's input stream callbacks. Chunks are sent via an mpsc channel to the FFT thread for visualization and appended to a shared recording buffer (Arc<Mutex<Vec<f32>>>) only when recording is active (controlled by an Arc<AtomicBool> flag).
- **FFT Processing Thread**: Accumulates audio chunks, applies a Hamming window to reduce spectral leakage, computes the FFT using RustFFT, extracts magnitudes for the first half of bins (0 to Nyquist frequency), and updates a shared frequency data buffer for real-time GUI plotting.
- **On-Demand Threads**: Spawned from the GUI for non-blocking operations:
  - **Playback**: Reads WAV samples with hound, builds a cpal output stream, and plays audio by copying samples in the output callback. An AtomicUsize tracks progress, with the thread sleeping until completion.
  - **Editing**: Reads WAV to a vector, pads for edge handling, applies STFT (Hann window, FFT on overlapping hops), zeros frequency bins overlapping the user-specified range, performs IFFT, and uses overlap-add to reconstruct the time-domain signal. The result is saved as a new WAV with hound.

### Data Flow:

- Microphone input → cpal callback → mpsc to FFT (visualization) + recording buffer (if active).
- Recording buffer → Saved as WAV on stop.
- WAV files → Loaded for playback or edited via STFT (with frequency resolution based on buffer size and sample rate).

### GUI Integration: 
The egui app updates every frame, refreshing the file list, plotting frequency data from the shared buffer, and handling user interactions (buttons, popups).

This architecture ensures real-time responsiveness: The GUI remains interactive during recording/playback/editing, thanks to threading and shared state synchronization.

## Building and Running

### Prerequisites
- Rust (install via rustup).
- Cargo (included with Rust).

Next the repository can be cloned and run:

```bash
git clone
cargo run
```