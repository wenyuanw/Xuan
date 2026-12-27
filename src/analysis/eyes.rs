//! Windows ML inference on the analysis worker only. Models are embedded,
//! never downloaded at runtime. No face descriptor is computed or retained.
use crate::decode::Frame;
use windows::{
    AI::MachineLearning::{
        LearningModel, LearningModelBinding, LearningModelDevice, LearningModelDeviceKind,
        LearningModelEvaluationResult, LearningModelSession, TensorFloat,
    },
    Storage::Streams::{DataWriter, InMemoryRandomAccessStream, RandomAccessStreamReference},
    Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize},
    core::{Error, HSTRING, Interface, Result},
};

struct Runtime;
impl Drop for Runtime {
    fn drop(&mut self) {
        unsafe { RoUninitialize() }
    }
}
struct Net {
    session: LearningModelSession,
    name: HSTRING,
    size: usize,
}
impl Net {
    fn new(data: &[u8], size: usize) -> Result<Self> {
        let stream = InMemoryRandomAccessStream::new()?;
        let writer = DataWriter::new()?;
        writer.WriteBytes(data)?;
        stream.WriteAsync(&writer.DetachBuffer()?)?.join()?;
        stream.Seek(0)?;
        let reference = RandomAccessStreamReference::CreateFromStream(&stream)?;
        let model = LearningModel::LoadFromStream(&reference)?;
        let name = model.InputFeatures()?.GetAt(0)?.Name()?;
        // The GPU stays available to Direct2D and real-time navigation.
        let device = LearningModelDevice::Create(LearningModelDeviceKind::Cpu)?;
        // Use one worker, with no spinning while idle, on runtimes exposing
        // the native options. Earlier Windows ML releases use their defaults.
        let session = (|| -> Result<LearningModelSession> {
            use windows::{
                AI::MachineLearning::LearningModelSessionOptions,
                Win32::System::WinRT::ML::{
                    ILearningModelSessionOptionsNative, ILearningModelSessionOptionsNative1,
                },
            };
            let options = LearningModelSessionOptions::new()?;
            let threads = options.cast::<ILearningModelSessionOptionsNative>()?;
            unsafe {
                threads.SetIntraOpNumThreadsOverride(1)?;
            }
            if let Ok(idle) = options.cast::<ILearningModelSessionOptionsNative1>() {
                unsafe {
                    let _ = idle.SetIntraOpThreadSpinning(0);
                }
            }
            LearningModelSession::CreateFromModelOnDeviceWithSessionOptions(
                &model, &device, &options,
            )
        })()
        .or_else(|_| LearningModelSession::CreateFromModelOnDevice(&model, &device))?;
        Ok(Self {
            session,
            name,
            size,
        })
    }
    fn run(&self, src: &[f32]) -> Result<LearningModelEvaluationResult> {
        let n = self.size as i64;
        let shape = if self.size == SIZE {
            [1, 3, n, n]
        } else {
            [1, n, n, 3]
        };
        let tensor = TensorFloat::CreateFromShapeArrayAndDataArray(&shape, src)?;
        let bind = LearningModelBinding::CreateFromSession(&self.session)?;
        bind.Bind(&self.name, &tensor)?;
        let eval = self.session.Evaluate(&bind, &HSTRING::new())?;
        if !eval.Succeeded()? {
            return Err(Error::from_hresult(windows::core::HRESULT(
                eval.ErrorStatus()?,
            )));
        }
        Ok(eval)
    }
}
fn tensor(eval: &LearningModelEvaluationResult, name: &str, n: usize) -> Result<Vec<f32>> {
    let output = eval
        .Outputs()?
        .Lookup(&HSTRING::from(name))?
        .cast::<TensorFloat>()?;
    let view = output.GetAsVectorView()?;
    let mut data = vec![0.; n];
    if view.Size()? as usize != n || view.GetMany(0, &mut data)? as usize != n {
        return Err(Error::from_hresult(
            windows::Win32::Foundation::E_UNEXPECTED,
        ));
    }
    Ok(data)
}

const SIZE: usize = 640;
pub(super) struct Detector {
    faces: Net,
    eyes: Net,
    input: Vec<f32>,
    _runtime: Runtime,
}

#[derive(Clone, Copy, Debug)]
struct Face {
    confidence: f32,
    eyes: [(f32, f32); 2],
    dx: f32,
    dy: f32,
    d: f32,
    mouth: (f32, f32),
}

#[derive(Default, Debug, Clone, Copy)]
pub struct Portrait {
    pub assessed: u8,
    pub closed: bool,
    /// Preview position of a suspected blink or the largest usable eye pair for
    /// voluntary zoom. Only kept for this album session, never serialized.
    pub center: Option<(f32, f32)>,
}

impl Detector {
    pub fn new() -> Result<Self> {
        unsafe { RoInitialize(RO_INIT_MULTITHREADED)? };
        let runtime = Runtime;
        let faces = Net::new(include_bytes!("../../assets/models/yunet.onnx"), SIZE)?;
        let eyes = Net::new(
            include_bytes!("../../assets/models/face-landmarks.onnx"),
            256,
        )?;
        Ok(Self {
            faces,
            eyes,
            input: vec![0.; 3 * SIZE * SIZE],
            _runtime: runtime,
        })
    }

    fn find(&mut self, frame: &Frame) -> Result<Vec<Face>> {
        let (w, h) = (frame.width as usize, frame.height as usize);
        let scale = SIZE as f32 / w.max(h) as f32;
        let (dw, dh) = (
            (w as f32 * scale).round() as usize,
            (h as f32 * scale).round() as usize,
        );
        let (ox, oy) = ((SIZE - dw) / 2, (SIZE - dh) / 2);
        self.input.fill(0.);
        for y in 0..dh {
            let row = (y * h / dh) * w;
            let at = (y + oy) * SIZE + ox;
            for x in 0..dw {
                let index = (row + x * w / dw) * 4;
                for c in 0..3 {
                    self.input[at + x + c * SIZE * SIZE] = f32::from(frame.pixels[index + c]);
                }
            }
        }
        let eval = self.faces.run(&self.input)?;
        let mut candidates = Vec::new();
        for stride in [8, 16, 32] {
            let cells = SIZE / stride;
            let len = cells * cells;
            let cls = tensor(&eval, &format!("cls_{stride}"), len)?;
            let obj = tensor(&eval, &format!("obj_{stride}"), len)?;
            let mut kps = None;
            for i in 0..len {
                let confidence = (cls[i].clamp(0., 1.) * obj[i].clamp(0., 1.)).sqrt();
                if !confidence.is_finite() || confidence < 0.76 {
                    continue;
                }
                if kps.is_none() {
                    kps = Some(tensor(&eval, &format!("kps_{stride}"), len * 10)?);
                }
                let key = kps.as_ref().unwrap();
                let point = |j: usize| {
                    let x = ((i % cells) as f32 + key[i * 10 + j * 2]) * stride as f32;
                    let y = ((i / cells) as f32 + key[i * 10 + j * 2 + 1]) * stride as f32;
                    ((x - ox as f32) / scale, (y - oy as f32) / scale)
                };
                let eyes = [point(0), point(1)];
                let dx = eyes[1].0 - eyes[0].0;
                let dy = eyes[1].1 - eyes[0].1;
                let d = dx.hypot(dy);
                let nose = point(2);
                let behind = (nose.1 - eyes[0].1) * dx - (nose.0 - eyes[0].0) * dy;
                let border = 0.10 * d;
                let l = point(3);
                let r = point(4);
                let mouth = ((l.0 + r.0) * 0.5, (l.1 + r.1) * 0.5);
                if !(d >= 21.
                    && dx > 0.68 * d
                    && behind > 0.10 * d * d
                    && behind < 1.25 * d * d
                    && eyes.iter().all(|&(x, y)| {
                        x > border && y > border && x + border < w as f32 && y + border < h as f32
                    }))
                {
                    continue;
                }
                candidates.push(Face {
                    mouth,
                    confidence,
                    eyes,
                    dx,
                    dy,
                    d,
                });
            }
        }
        candidates.sort_unstable_by(|a, b| b.confidence.total_cmp(&a.confidence));
        let mut faces: Vec<Face> = vec![];
        for f in candidates {
            if !faces.iter().any(|g| {
                (g.eyes[0].0 - f.eyes[0].0).hypot(g.eyes[0].1 - f.eyes[0].1) < 0.65 * g.d.max(f.d)
            }) {
                faces.push(f);
                if faces.len() == 10 {
                    break;
                }
            }
        }
        faces.sort_unstable_by(|a, b| b.d.total_cmp(&a.d));
        Ok(faces)
    }

    /// Align the crop to the two coarse landmarks. Estimate the opening
    /// normal to each eye's corner line so camera roll is not counted as
    /// extra lid height. Output coordinates are local to the 256 px crop.
    fn eyelids(&self, frame: &Frame, face: &Face, factor: f32) -> Result<Option<[f32; 2]>> {
        let (w, h) = (frame.width as usize, frame.height as usize);
        let (cx, cy) = (
            face.eyes[0].0 + 0.5 * face.dx,
            face.eyes[0].1 + 0.5 * face.dy,
        );
        let depth =
            ((face.mouth.1 - cy) * face.dx - (face.mouth.0 - cx) * face.dy) / (face.d * face.d);
        let edge = factor * depth.clamp(1., 1.6);
        let mut crop = vec![0.; 3 * 256 * 256];
        for y in 0..256 {
            let v = (y as f32 - 127.5) * (edge / 256.) + 0.33 * depth.clamp(0.7, 1.6);
            for x in 0..256 {
                let u = (x as f32 - 127.5) * (edge / 256.);
                let fx = (cx + u * face.dx - v * face.dy).clamp(0., (w - 2) as f32);
                let fy = (cy + v * face.dx + u * face.dy).clamp(0., (h - 2) as f32);
                let at = (fy as usize * w + fx as usize) * 4;
                let (ax, ay) = (fx.fract(), fy.fract());
                for c in 0..3 {
                    let sample = |offset| f32::from(frame.pixels[at + 2 - c + offset]);
                    let a = sample(0) * (1. - ax) + sample(4) * ax;
                    let b = sample(4 * w) * (1. - ax) + sample(4 * w + 4) * ax;
                    crop[(y * 256 + x) * 3 + c] = (a * (1. - ay) + b * ay) / 255.;
                }
            }
        }
        let output = self.eyes.run(&crop)?;
        let presence = tensor(&output, "Identity_1", 1)?[0];
        if !presence.is_finite() || presence < 1. {
            return Ok(None);
        }
        let marks = tensor(&output, "Identity", 478 * 3)?;
        let point = |i: usize| (marks[i * 3], marks[i * 3 + 1]);
        let openness = |a, b, pairs: [(usize, usize); 3]| {
            let (x, y) = point(a);
            let (xx, yy) = point(b);
            let (dx, dy) = (xx - x, yy - y);
            let width2 = dx * dx + dy * dy;
            let dz = marks[a * 3 + 2] - marks[b * 3 + 2];
            let projected = width2.sqrt() * (width2 + dz * dz).sqrt();
            if !(100.0..=3600.0).contains(&width2) {
                return f32::NAN;
            }
            pairs
                .into_iter()
                .map(|(top, bottom)| {
                    let (x1, y1) = point(top);
                    let (x2, y2) = point(bottom);
                    ((y2 - y1) * dx - (x2 - x1) * dy).abs() / projected
                })
                .sum::<f32>()
                / 3.
        };
        let left = openness(33, 133, [(160, 144), (159, 145), (158, 153)]);
        let right = openness(362, 263, [(385, 380), (386, 374), (387, 373)]);
        if !left.is_finite() || !right.is_finite() {
            return Ok(None);
        }
        Ok(Some([left, right]))
    }

    pub fn assess(&mut self, frame: &Frame) -> Result<Portrait> {
        let mut result = Portrait::default();
        for face in self.find(frame)? {
            let Some([left, right]) = self.eyelids(frame, &face, 3.7)? else {
                continue;
            };
            let closed = left.max(right) < 0.20 && (left + right) * 0.5 < 0.17;
            if result.center.is_none() || closed && !result.closed {
                result.center = Some((
                    (face.eyes[0].0 + face.dx * 0.5) / frame.width as f32,
                    (face.eyes[0].1 + face.dy * 0.5) / frame.height as f32,
                ));
            }
            result.closed |= closed;
            result.assessed += 1;
        }
        Ok(result)
    }
}

#[cfg(test)]
#[test]
#[ignore = "requires an open-eyed and a closed-eyed test portrait in XUAN_TEST_EYES"]
fn eye_probe() {
    use crate::{
        catalog::Catalog,
        decode::{Decoder, Level},
    };
    let mut decoder = Decoder::new().unwrap();
    let mut detector = Detector::new().unwrap();
    let root = std::env::var_os("XUAN_TEST_EYES").unwrap();
    let album = Catalog::read(std::path::Path::new(&root)).unwrap();
    let mut types = [false; 2];
    let mut cases = [0; 6];
    for p in &album.photos {
        let expected = p.stem().contains("closed");
        let mut f = decoder.decode(p, false, Level::GridFine).unwrap();
        super::signal::upright(&mut f);
        let now = std::time::Instant::now();
        let result = detector.assess(&f).unwrap();
        println!(
            "closed={expected}, assessed={} flag={} time={:?}",
            result.assessed,
            result.closed,
            now.elapsed()
        );
        cases[3 * usize::from(expected)
            + if result.assessed == 0 {
                0
            } else if result.closed {
                2
            } else {
                1
            }] += 1;
        if result.assessed > 0 && result.closed == expected {
            types[usize::from(expected)] = true;
        }
    }
    println!(
        "grade [unassessed, not flagged, flagged] open={:?} closed={:?}",
        &cases[..3],
        &cases[3..]
    );
    assert_eq!(types, [true, true]);
}
