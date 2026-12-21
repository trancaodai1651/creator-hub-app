#[path = "../../src-tauri/src/commands/highlight/timeline.rs"]
mod timeline;

#[test]
fn ffmpeg_real_frame_scan_and_cut() {
    use std::{fs, io::Cursor, process::Command};
    let (Ok(ffmpeg), Ok(ffprobe)) = (
        std::env::var("HIGHLIGHT_FFMPEG"),
        std::env::var("HIGHLIGHT_FFPROBE"),
    ) else {
        return;
    };
    let root =
        std::env::temp_dir().join(format!("creator-hub-highlight-test-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let input = root.join("fixture.mp4");
    let output = root.join("cut.mp4");
    let generated = Command::new(&ffmpeg)
        .args([
            "-nostdin",
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "color=c=black:s=320x180:r=25:d=5",
            "-f",
            "lavfi",
            "-i",
            "testsrc2=size=320x180:rate=25:duration=7",
            "-f",
            "lavfi",
            "-i",
            "color=c=black:s=320x180:r=25:d=4",
            "-f",
            "lavfi",
            "-i",
            "sine=frequency=440:sample_rate=16000:duration=7",
            "-filter_complex",
            "[0:v][1:v][2:v]concat=n=3:v=1:a=0[v]",
            "-map",
            "[v]",
            "-map",
            "3:a",
            "-c:v",
            "libx264",
            "-pix_fmt",
            "yuv420p",
            "-c:a",
            "aac",
        ])
        .arg(&input)
        .output()
        .unwrap();
    assert!(
        generated.status.success(),
        "{}",
        String::from_utf8_lossy(&generated.stderr)
    );
    let video = Command::new(&ffmpeg)
        .args(["-nostdin", "-v", "error", "-i"])
        .arg(&input)
        .args([
            "-map",
            "0:V:0",
            "-an",
            "-vf",
            timeline::VIDEO_FILTER,
            "-fps_mode",
            "passthrough",
            "-f",
            "null",
            "-",
        ])
        .output()
        .unwrap();
    assert!(
        video.status.success(),
        "{}",
        String::from_utf8_lossy(&video.stderr)
    );
    let mut scan = timeline::Timeline::new(16.0).unwrap();
    scan.scan_video(Cursor::new(video.stdout), |_| {}).unwrap();
    assert_eq!(scan.frame_times.len(), 400);
    let audio = Command::new(&ffmpeg)
        .args(["-nostdin", "-v", "error", "-i"])
        .arg(&input)
        .args([
            "-map",
            "0:a:0",
            "-vn",
            "-af",
            timeline::AUDIO_FILTER,
            "-f",
            "null",
            "-",
        ])
        .output()
        .unwrap();
    assert!(
        audio.status.success(),
        "{}",
        String::from_utf8_lossy(&audio.stderr)
    );
    scan.scan_audio(Cursor::new(audio.stdout), |_| {}).unwrap();
    assert!(scan.audio_windows >= 28);
    let clips = timeline::choose_candidates(&scan, &[], 3.0, 5.0, 1);
    assert_eq!(clips.len(), 1);
    assert!(clips[0].start >= 4.8 && clips[0].end <= 12.2, "{:?}", clips);
    let cut = Command::new(&ffmpeg)
        .args([
            "-nostdin",
            "-v",
            "error",
            "-ss",
            "8.200000",
            "-accurate_seek",
            "-i",
        ])
        .arg(&input)
        .args([
            "-map",
            "0:V:0",
            "-map",
            "0:a:0?",
            "-c:v",
            "libx264",
            "-pix_fmt",
            "yuv420p",
            "-c:a",
            "aac",
            "-t",
            "3.160000",
            "-fps_mode",
            "passthrough",
            "-video_track_timescale",
            "90000",
        ])
        .arg(&output)
        .output()
        .unwrap();
    assert!(
        cut.status.success(),
        "{}",
        String::from_utf8_lossy(&cut.stderr)
    );
    let probe = Command::new(&ffprobe)
        .args([
            "-v",
            "error",
            "-select_streams",
            "v:0",
            "-count_frames",
            "-show_entries",
            "stream=nb_read_frames",
            "-of",
            "default=noprint_wrappers=1:nokey=1",
        ])
        .arg(&output)
        .output()
        .unwrap();
    // 3.16 * 25 == 79 frames, even though the source audio ended before the cut.
    assert_eq!(String::from_utf8_lossy(&probe.stdout).trim(), "79");
    fs::remove_file(input).unwrap();
    fs::remove_file(output).unwrap();
    fs::remove_dir(root).unwrap();
}
