use std::io::BufRead;

pub const VIDEO_FILTER: &str = "scale=640:640:force_original_aspect_ratio=decrease:force_divisible_by=2:flags=area,format=yuv420p,signalstats,scdet=t=10,settb=expr=1/1000000,metadata=mode=print:file='pipe\\:1'";
pub const AUDIO_FILTER: &str = "aresample=16000,aformat=channel_layouts=mono,asetnsamples=n=4000:p=0,astats=metadata=1:reset=1,asettb=expr=1/1000000,ametadata=mode=print:key=lavfi.astats.Overall.RMS_level:file='pipe\\:1'";

#[derive(Clone, Debug)]
pub struct SpeechPiece {
    pub start: f64,
    pub end: f64,
    pub text: String,
}

#[derive(Clone, Debug, Default)]
pub struct Second {
    pub frames: u32,
    pub motion_sum: f64,
    pub motion_peak: f64,
    pub scenes: u32,
    pub dark: u32,
    pub still: u32,
    pub audio_windows: u32,
    pub audio_active: u32,
    pub rms_peak: f64,
    pub speech: f64,
}

impl Second {
    pub fn motion(&self) -> f64 {
        self.motion_sum / f64::from(self.frames.max(1))
    }
    pub fn dark_ratio(&self) -> f64 {
        f64::from(self.dark) / f64::from(self.frames.max(1))
    }
    pub fn audio_ratio(&self) -> f64 {
        f64::from(self.audio_active) / f64::from(self.audio_windows.max(1))
    }
    pub fn score(&self) -> f64 {
        if self.frames == 0 {
            return 0.0;
        }
        let movement = (self.motion() / 14.0).clamp(0.0, 1.0);
        let peak = (self.motion_peak / 35.0).clamp(0.0, 1.0);
        let activity = self.audio_ratio();
        let speech = self.speech.clamp(0.0, 1.0);
        let scene = (f64::from(self.scenes) / 2.0).min(1.0);
        let still = f64::from(self.still) / f64::from(self.frames);
        // A quiet but moving scene, or a motionless person speaking, can
        // still be interesting. Black video and silent frozen frames cannot.
        (0.08 + 0.31 * movement + 0.16 * peak + 0.14 * scene + 0.17 * activity + 0.30 * speech
            - 0.55 * self.dark_ratio()
            - 0.20 * still * (1.0 - speech) * (1.0 - activity))
            .clamp(0.0, 1.0)
    }
}

#[derive(Default, Debug)]
struct MetadataRow {
    time: Option<f64>,
    motion: Option<f64>,
    high: Option<f64>,
    avg: Option<f64>,
    scene: Option<f64>,
    rms: Option<f64>,
}

#[derive(Debug)]
pub struct Timeline {
    pub duration: f64,
    pub seconds: Vec<Second>,
    pub frame_times: Vec<f64>,
    pub scene_times: Vec<f64>,
    pub quiet_edges: Vec<f64>,
    pub word_starts: Vec<f64>,
    pub word_ends: Vec<f64>,
    pub audio_windows: usize,
}

impl Timeline {
    pub fn new(duration: f64) -> Result<Self, String> {
        if !duration.is_finite() || duration <= 0.0 || duration > 86_400.0 {
            return Err("Unsupported video duration (maximum 24 hours).".into());
        }
        Ok(Self {
            duration,
            seconds: vec![
                Second {
                    rms_peak: -120.0,
                    ..Second::default()
                };
                duration.ceil() as usize
            ],
            frame_times: Vec::new(),
            scene_times: Vec::new(),
            quiet_edges: Vec::new(),
            word_starts: Vec::new(),
            word_ends: Vec::new(),
            audio_windows: 0,
        })
    }

    fn bin(&self, time: f64) -> Option<usize> {
        (time.is_finite() && time >= -0.001 && time < self.duration)
            .then(|| time.max(0.0).floor() as usize)
    }

    pub fn scan_video(
        &mut self,
        reader: impl BufRead,
        mut progress: impl FnMut(f64),
    ) -> Result<(), String> {
        read_metadata(reader, |row| {
            let Some(time) = row.time else {
                return;
            };
            let Some(index) = self.bin(time) else {
                return;
            };
            let time = time.max(0.0);
            if self.frame_times.last().is_some_and(|last| time < *last) {
                return;
            }
            self.frame_times.push(time);
            let second = &mut self.seconds[index];
            second.frames += 1;
            let motion = row.motion.unwrap_or(0.0).max(0.0);
            second.motion_sum += motion;
            second.motion_peak = second.motion_peak.max(motion);
            if row.high.unwrap_or(255.0) <= 32.0 && row.avg.unwrap_or(255.0) <= 27.0 {
                second.dark += 1;
            }
            if motion <= 0.25 {
                second.still += 1;
            }
            if row.scene.unwrap_or(0.0) >= 10.0 {
                second.scenes += 1;
                self.scene_times.push(time);
            }
            progress(time);
        })
    }

    pub fn scan_audio(
        &mut self,
        reader: impl BufRead,
        mut progress: impl FnMut(f64),
    ) -> Result<(), String> {
        let mut previous = None;
        read_metadata(reader, |row| {
            let (Some(time), Some(rms)) = (row.time, row.rms) else {
                return;
            };
            let Some(index) = self.bin(time) else {
                return;
            };
            let rms = if rms.is_finite() {
                rms.clamp(-120.0, 0.0)
            } else {
                -120.0
            };
            let active = rms >= -36.0;
            let second = &mut self.seconds[index];
            second.audio_windows += 1;
            self.audio_windows += 1;
            if active {
                second.audio_active += 1;
            }
            second.rms_peak = second.rms_peak.max(rms);
            if previous.is_some_and(|last| last != active) {
                self.quiet_edges.push(time);
            }
            previous = Some(active);
            progress(time);
        })
    }

    pub fn add_speech(&mut self, speech: &[SpeechPiece]) {
        for piece in speech {
            if !piece.start.is_finite() || !piece.end.is_finite() || piece.end <= piece.start {
                continue;
            }
            let start = piece.start.clamp(0.0, self.duration);
            let end = piece.end.clamp(start, self.duration);
            for index in start.floor() as usize..(end.ceil() as usize).min(self.seconds.len()) {
                let overlap = (end.min(index as f64 + 1.0) - start.max(index as f64)).max(0.0);
                self.seconds[index].speech = (self.seconds[index].speech + overlap).min(1.0);
            }
        }
    }

    pub fn add_word_edges(&mut self, words: &[SpeechPiece]) {
        self.word_starts = words
            .iter()
            .map(|word| word.start)
            .filter(|n| n.is_finite())
            .collect();
        self.word_ends = words
            .iter()
            .map(|word| word.end)
            .filter(|n| n.is_finite())
            .collect();
        self.word_starts.sort_by(f64::total_cmp);
        self.word_ends.sort_by(f64::total_cmp);
    }

    pub fn frame_at_or_after(&self, time: f64) -> f64 {
        // FFmpeg reports presentation timestamps, including variable frame rates.
        let index = self
            .frame_times
            .partition_point(|frame| *frame + 0.000_001 < time);
        self.frame_times
            .get(index)
            .copied()
            .unwrap_or(self.duration)
            .min(self.duration)
    }
}

fn read_metadata(
    reader: impl BufRead,
    mut row_handler: impl FnMut(MetadataRow),
) -> Result<(), String> {
    let mut row = MetadataRow::default();
    for line in reader.lines() {
        let line = line.map_err(|error| error.to_string())?;
        if line.starts_with("frame:") {
            if row.time.is_some() {
                row_handler(std::mem::take(&mut row));
            }
            // pts_time is formatted with limited significant digits by
            // FFmpeg; integer PTS in our microsecond timebase stays precise
            // even hours into the source.
            row.time = line
                .split("pts:")
                .nth(1)
                .and_then(|s| s.split_whitespace().next())
                .and_then(|s| s.parse::<i64>().ok())
                .map(|pts| pts as f64 / 1_000_000.0);
        } else if let Some((key, value)) = line.split_once('=') {
            let value = value.trim().parse::<f64>().ok();
            match key {
                "lavfi.signalstats.YDIF" => row.motion = value.filter(|x| x.is_finite()),
                "lavfi.signalstats.YHIGH" => row.high = value.filter(|x| x.is_finite()),
                "lavfi.signalstats.YAVG" => row.avg = value.filter(|x| x.is_finite()),
                "lavfi.scd.score" => row.scene = value.filter(|x| x.is_finite()),
                "lavfi.astats.Overall.RMS_level" => row.rms = value,
                _ => {}
            }
        }
    }
    if row.time.is_some() {
        row_handler(row);
    }
    Ok(())
}

#[derive(Clone, Debug)]
pub struct Candidate {
    pub start: f64,
    pub end: f64,
    pub score: f64,
}

fn inside_speech(time: f64, speech: &[SpeechPiece]) -> bool {
    let index = speech.partition_point(|piece| piece.end <= time + 0.04);
    speech
        .get(index)
        .is_some_and(|piece| piece.start + 0.04 < time && time < piece.end - 0.04)
}

fn near_boundary(
    target: f64,
    low: f64,
    high: f64,
    speech: &[SpeechPiece],
    edges: &[f64],
    words: &[f64],
    starting: bool,
) -> f64 {
    let mut best = target.clamp(low, high);
    let mut cost = if inside_speech(best, speech) {
        4.0
    } else {
        1.6
    };
    let left = low.max(target - 3.0);
    let right = high.min(target + 3.0);
    let index = speech.partition_point(|piece| piece.end < left);
    for piece in speech[index..]
        .iter()
        .take_while(|piece| piece.start <= right + 3.0)
    {
        let time = if starting {
            piece.start - 0.08
        } else {
            piece.end + 0.08
        };
        if time < left || time > right || inside_speech(time, speech) {
            continue;
        }
        let candidate_cost = (time - target).abs() * 0.6;
        if candidate_cost < cost {
            best = time;
            cost = candidate_cost;
        }
    }
    let index = edges.partition_point(|edge| *edge < left);
    for &edge in edges[index..].iter().take_while(|edge| **edge <= right) {
        if inside_speech(edge, speech) {
            continue;
        }
        let candidate_cost = 0.45 + (edge - target).abs() * 0.75;
        if candidate_cost < cost {
            best = edge;
            cost = candidate_cost;
        }
    }
    if inside_speech(best, speech) {
        let word_left = left.max(target - 1.0);
        let word_right = right.min(target + 1.0);
        let index = words.partition_point(|edge| *edge < word_left);
        for &edge in words[index..]
            .iter()
            .take_while(|edge| **edge <= word_right)
        {
            let candidate_cost = 2.0 + (edge - target).abs();
            if candidate_cost < cost {
                best = edge;
                cost = candidate_cost;
            }
        }
    }
    best
}

/// Score windows across the entire timeline, then align endpoints to real PTS
/// and prefer scene, audio and speech boundaries. Never return overlapping cuts.
pub fn choose_candidates(
    timeline: &Timeline,
    speech: &[SpeechPiece],
    min: f64,
    max: f64,
    count: usize,
) -> Vec<Candidate> {
    if timeline.frame_times.is_empty() || count == 0 {
        return Vec::new();
    }
    let total = timeline.duration;
    let min = min.max(0.1).min(total);
    let max = max.max(min).min(total);
    let mut edges = timeline.scene_times.clone();
    edges.extend_from_slice(&timeline.quiet_edges);
    edges.sort_by(f64::total_cmp);
    let mut speech = speech.to_vec();
    speech.retain(|p| p.start.is_finite() && p.end.is_finite() && p.end > p.start);
    // For overlapping ASR segments use monotonic end order in boundary lookup.
    speech.sort_by(|a, b| a.end.total_cmp(&b.end));
    let mut prefix = vec![0.0];
    for second in &timeline.seconds {
        prefix.push(prefix.last().unwrap() + second.score());
    }
    let mut rough = Vec::new();
    for i in 0..timeline.seconds.len() {
        let start = i as f64;
        if start + min > total + 0.000_001 {
            break;
        }
        for length in [min, (min + max) / 2.0, max] {
            let end = (start + length).min(total);
            let j = (end.ceil() as usize).min(timeline.seconds.len());
            if j <= i {
                continue;
            }
            let average = (prefix[j] - prefix[i]) / (j - i) as f64;
            let score = average + 0.025 * ((end - start) / max);
            if average >= 0.075 {
                rough.push(Candidate {
                    start,
                    end,
                    score: score.min(1.0),
                });
            }
        }
    }
    rough.sort_by(|a, b| {
        b.score
            .total_cmp(&a.score)
            .then_with(|| a.start.total_cmp(&b.start))
    });
    let mut selected: Vec<Candidate> = Vec::new();
    for mut item in rough {
        if selected.len() >= count {
            break;
        }
        if selected
            .iter()
            .any(|other| item.start < other.end - 0.1 && item.end > other.start + 0.1)
        {
            continue;
        }
        let low = (item.end - max).max(0.0);
        let high = (item.end - min).max(low);
        item.start = timeline.frame_at_or_after(near_boundary(
            item.start,
            low,
            high,
            &speech,
            &edges,
            &timeline.word_starts,
            true,
        ));
        let low = (item.start + min).min(total);
        let high = (item.start + max).min(total);
        item.end = timeline.frame_at_or_after(near_boundary(
            item.end,
            low,
            high,
            &speech,
            &edges,
            &timeline.word_ends,
            false,
        ));
        // End is exclusive: use the previous frame PTS when snapping forward
        // would exceed the requested maximum.
        if item.end > high + 0.000_001 {
            let pos = timeline
                .frame_times
                .partition_point(|frame| *frame <= high + 0.000_001);
            if pos > 0 {
                item.end = timeline.frame_times[pos - 1];
            }
        }
        // Allow at most one final-frame interval below the requested minimum.
        if item.end <= item.start
            || item.end - item.start < min - 0.1
            || item.end - item.start > max + 0.000_001
            || selected
                .iter()
                .any(|other| item.start < other.end && item.end > other.start)
        {
            continue;
        }
        selected.push(item);
    }
    selected.sort_by(|a, b| a.start.total_cmp(&b.start));
    selected
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;
    #[test]
    fn variable_pts_and_last_frame_are_preserved() {
        let mut t = Timeline::new(2.0).unwrap();
        t.scan_video(Cursor::new("frame:0 pts:0 pts_time:0\nlavfi.signalstats.YDIF=0\nframe:1 pts:33000 pts_time:0.033\nlavfi.signalstats.YDIF=3\nframe:2 pts:1100000 pts_time:1.1\nlavfi.scd.score=35\n"), |_| {}).unwrap();
        assert_eq!(t.frame_times, vec![0.0, 0.033, 1.1]);
        assert_eq!(t.frame_at_or_after(0.034), 1.1);
        assert_eq!(t.frame_at_or_after(1.2), 2.0);
        assert_eq!(t.seconds[1].scenes, 1);
    }
    #[test]
    fn long_video_keeps_microseconds_despite_rounded_pts_time() {
        let mut t = Timeline::new(18000.0).unwrap();
        t.scan_video(
            Cursor::new("frame:0 pts:12345012345 pts_time:12345\n"),
            |_| {},
        )
        .unwrap();
        assert_eq!(t.frame_times, vec![12345.012345]);
    }
    #[test]
    fn silence_and_audio_are_aggregated_by_timestamp() {
        let mut t = Timeline::new(2.0).unwrap();
        t.scan_audio(Cursor::new("frame:0 pts:0 pts_time:0\nlavfi.astats.Overall.RMS_level=-inf\nframe:1 pts:250000 pts_time:0.25\nlavfi.astats.Overall.RMS_level=-20\nframe:2 pts:1000000 pts_time:1\nlavfi.astats.Overall.RMS_level=-19\n"), |_| {}).unwrap();
        assert_eq!(t.audio_windows, 3);
        assert_eq!(t.seconds[0].audio_ratio(), 0.5);
        assert_eq!(t.quiet_edges, vec![0.25]);
    }
    #[test]
    fn finds_late_action_avoids_black_and_overlap() {
        let mut t = Timeline::new(60.0).unwrap();
        t.frame_times = (0..1500).map(|i| i as f64 / 25.0).collect();
        for (i, s) in t.seconds.iter_mut().enumerate() {
            s.frames = 25;
            if (35..55).contains(&i) {
                s.motion_sum = 250.0;
                s.motion_peak = 23.0;
                s.audio_windows = 4;
                s.audio_active = 4;
            } else {
                s.dark = 25;
                s.still = 25;
            }
        }
        let candidates = choose_candidates(&t, &[], 7.0, 12.0, 3);
        assert!(!candidates.is_empty());
        assert!(candidates.iter().all(|c| c.start >= 32.0
            && c.end <= 58.0
            && c.end - c.start >= 6.9
            && c.end - c.start <= 12.000001));
        assert!(candidates.windows(2).all(|w| w[0].end <= w[1].start));
    }
    #[test]
    fn all_black_silent_has_no_invented_highlight() {
        let mut t = Timeline::new(7.0).unwrap();
        t.frame_times = (0..175).map(|i| i as f64 / 25.0).collect();
        for s in &mut t.seconds {
            s.frames = 25;
            s.dark = 25;
            s.still = 25;
        }
        assert!(choose_candidates(&t, &[], 5.0, 8.0, 3).is_empty());
    }
    #[test]
    fn short_clip_and_speech_boundary() {
        let mut t = Timeline::new(6.0).unwrap();
        t.frame_times = (0..150).map(|i| i as f64 / 25.0).collect();
        for s in &mut t.seconds {
            s.frames = 25;
            s.still = 25;
        }
        let speech = vec![SpeechPiece {
            start: 0.5,
            end: 5.5,
            text: "Test sentence.".into(),
        }];
        t.add_speech(&speech);
        let chosen = choose_candidates(&t, &speech, 10.0, 20.0, 3);
        assert_eq!(chosen.len(), 1);
        assert_eq!((chosen[0].start, chosen[0].end), (0.0, 6.0));
    }
}
