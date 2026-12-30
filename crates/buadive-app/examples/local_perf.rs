//! Offline CPU benchmarks. Run with cargo run --release --locked -p buadive-app --example local_perf
//! Uses generated data only. Does not open the microphone, screen, disk log or a provider.
use buadive_core::{RunTrace, TraceEvent, TraceEventKind, TraceStore};
use buadive_cursor::typography::{draw_text, inter};
use buadive_voice::{ContextSpeechCorrector, Resampler16k};
use std::{hint::black_box, time::Instant};
use tiny_skia::Pixmap;

fn measure(label: &str, iterations: u32, mut run: impl FnMut()) {
    run();
    let mut times = [0.0; 11];
    for sample in &mut times {
        let start = Instant::now();
        for _ in 0..iterations {
            run();
        }
        *sample = start.elapsed().as_secs_f64() * 1e6 / f64::from(iterations);
    }
    times.sort_by(f64::total_cmp);
    println!("{label} median_us={:.3} p90_us={:.3}", times[5], times[9]);
}

fn main() {
    for rate in [48_000, 44_100] {
        let pcm: Vec<f32> = (0..rate)
            .flat_map(|i| {
                let x = ((i as f32 * 0.047).sin() * 0.6).clamp(-1., 1.);
                [x, x * 0.9]
            })
            .collect();
        measure(&format!("resample_{rate}_stereo_1s"), 3, || {
            let mut input = Resampler16k::new(rate, 2);
            let mut count = 0;
            for chunk in pcm.chunks_exact(rate as usize / 50) {
                count += black_box(input.push_interleaved(black_box(chunk))).len();
            }
            assert!(count.abs_diff(16_000) < 10);
        });
    }

    let corrector = ContextSpeechCorrector::new();
    let mut apps: Vec<_> = (0..199).map(|n| format!("App{n:03}")).collect();
    apps.push("Blender".to_string());
    corrector.set_installed_apps(apps);
    corrector.set_visible_labels("Canvas", (0..55).map(|n| format!("Label{n:02}")).collect());
    measure("speech_correction_255_names", 200, || {
        let corrected =
            corrector.correct(black_box("Open Blendar and switch to the drawing panel"));
        assert_eq!(
            corrected.corrected,
            "Open Blender and switch to the drawing panel"
        );
        black_box(corrected);
    });

    let mut pixels = Pixmap::new(480, 56).unwrap();
    let regular = inter(false).unwrap();
    let bold = inter(true).unwrap();
    measure("overlay_two_lines", 200, || {
        pixels.fill(tiny_skia::Color::TRANSPARENT);
        draw_text(
            &mut pixels,
            bold,
            "Drawing the roof and windows",
            16.,
            8,
            19,
            (255, 255, 255),
        );
        draw_text(
            &mut pixels,
            regular,
            "Checking the canvas before the next step.",
            14.,
            8,
            42,
            (179, 184, 196),
        );
        black_box(pixels.data());
    });

    let store = TraceStore::new();
    let mut id = String::new();
    for _ in 0..10 {
        let mut run = RunTrace::new("Example", "offline", "fixture", "low");
        for step in 0..100 {
            run.events.push(TraceEvent::new(
                step,
                TraceEventKind::DomSnapshot,
                "UI",
                "a".repeat(1024),
            ));
        }
        id = store.start_run(run);
    }
    let mut runs = store.runs();
    measure("export_100_events", 30, || {
        black_box(runs.last().unwrap().to_markdown());
    });
    measure("timeline_append_10x100", 10, || {
        store.push_event(
            &id,
            TraceEvent::new(101, TraceEventKind::StatusUpdate, "Update", "Running"),
        );
        store.sync_runs(&mut runs);
        black_box(&runs);
    });
    assert_eq!(runs.last().unwrap().events.len(), 211);
}
