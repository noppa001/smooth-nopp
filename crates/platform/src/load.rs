//! How busy the graphics card is. The driver of NVIDIA knows best: Windows gets the work of a game that has the screen to
//! itself in lumps, and tells 100 % and 0 % in turn. For other cards, Windows adds up how long each engine of a card has been running, for all programs
//! together, which is read like the times of the processor. Where that is not to be had, the counters of every single
//! program are added up, after the GPU island of X1nDi/smooth.
use std::collections::{HashMap, VecDeque};
use std::time::{Duration, Instant};
use windows::core::{s, w, PCSTR, PCWSTR};
use windows::Wdk::Graphics::Direct3D::*;
use windows::Win32::Foundation::{FreeLibrary, HMODULE, LUID};
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32};
use windows::Win32::System::Performance::*;

#[derive(Default)]
pub struct Gpu {
    card: Option<LUID>,
    /// Looks to let pass before asking for the card again.
    rest: u8,
    /// How long each engine had been running at the last looks.
    seen: VecDeque<(Instant, Vec<i64>)>,
    last: Option<f32>,
    nvidia: Option<Nvidia>,
    /// What the driver told last, and when.
    told: Option<(Instant, f32)>,
    counted: Option<Counted>,
}
impl Gpu {
    /// A game hands over its work in lumps, so one look back is not enough for a steady number.
    const BACK: usize = 2;
    /// Looks closer together than this say nothing.
    const APART: Duration = Duration::from_millis(500);

    /// The busiest engine of the card with the most memory of its own, 0–1. Needs two looks before it knows.
    pub fn load(&mut self) -> Option<f32> {
        if self.seen.back().map(|b| b.0).max(self.told.map(|t| t.0)).is_some_and(|t| t.elapsed() < Self::APART) {
            return self.last;
        }
        if self.card.is_none() {
            if self.rest > 0 {
                self.rest -= 1;
            } else {
                let card = adapters().into_iter().filter(|a| !a.software).max_by_key(|a| a.total);
                self.nvidia = card.as_ref().filter(|a| a.nvidia).and_then(|_| Nvidia::open());
                self.card = card.map(|a| a.luid);
                // Until then, should this one not answer.
                self.rest = 15;
            }
        }
        if let Some(n) = &self.nvidia {
            if let Some(v) = n.load() {
                let was = self.told.replace((Instant::now(), v)).filter(|t| t.0.elapsed() < Duration::from_secs(10));
                self.last = Some(was.map_or(v, |t| (t.1 + v) / 2.0));
                (self.counted, self.seen) = Default::default();
                return self.last;
            }
            // The driver was replaced, or does not tell.
            (self.nvidia, self.told) = Default::default();
        }
        let Some(now) = self.card.and_then(running) else {
            self.card = None;
            self.seen.clear();
            self.last = None;
            return self.counted.get_or_insert_default().load();
        };
        self.counted = None;
        let at = Instant::now();
        // After a pause the average would be of long ago.
        self.seen.retain(|s| at - s.0 < Duration::from_secs(10) && s.1.len() == now.len());
        self.last = self.seen.front().map(|(t, was)| busiest(was, &now, at - *t));
        self.seen.push_back((at, now));
        while self.seen.len() > Self::BACK {
            self.seen.pop_front();
        }
        self.last
    }
}

/// NVML, which comes with the driver and is what `nvidia-smi` asks.
struct Nvidia {
    lib: HMODULE,
    cards: Vec<*mut std::ffi::c_void>,
    load: unsafe extern "C" fn(*mut std::ffi::c_void, *mut [u32; 2]) -> i32,
}
impl Nvidia {
    fn open() -> Option<Self> {
        type Plain = unsafe extern "C" fn() -> i32;
        unsafe {
            // Only the one of the driver, never one that lies about somewhere.
            let lib = LoadLibraryExW(w!("nvml.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
            let find = |name: PCSTR| GetProcAddress(lib, name);
            let made = (|| {
                let init: Plain = std::mem::transmute(find(s!("nvmlInit_v2"))?);
                let count: unsafe extern "C" fn(*mut u32) -> i32 = std::mem::transmute(find(s!("nvmlDeviceGetCount_v2"))?);
                let card: unsafe extern "C" fn(u32, *mut *mut std::ffi::c_void) -> i32 = std::mem::transmute(find(s!("nvmlDeviceGetHandleByIndex_v2"))?);
                let load = std::mem::transmute(find(s!("nvmlDeviceGetUtilizationRates"))?);
                if init() != 0 {
                    return None;
                }
                // From here on `drop` puts everything back.
                let mut out = Self { lib, cards: vec![], load };
                let mut n = 0;
                if count(&mut n) == 0 {
                    for i in 0..n.min(8) {
                        let mut c = std::ptr::null_mut();
                        if card(i, &mut c) == 0 {
                            out.cards.push(c);
                        }
                    }
                }
                Some(out)
            })();
            if made.is_none() {
                let _ = FreeLibrary(lib);
            }
            made
        }
    }
    /// The busiest card, 0–1.
    fn load(&self) -> Option<f32> {
        self.cards
            .iter()
            .filter_map(|c| {
                // The card itself, and its memory.
                let mut v = [0u32; 2];
                (unsafe { (self.load)(*c, &mut v) } == 0).then_some(v[0].min(100) as f32 / 100.0)
            })
            .reduce(f32::max)
    }
}
impl Drop for Nvidia {
    fn drop(&mut self) {
        unsafe {
            if let Some(f) = GetProcAddress(self.lib, s!("nvmlShutdown")) {
                std::mem::transmute::<_, unsafe extern "C" fn() -> i32>(f)();
            }
            let _ = FreeLibrary(self.lib);
        }
    }
}
/// Where there is such a card, or something that takes its place.
#[test]
#[ignore = "needs the driver of NVIDIA"]
fn nvidia_tells() {
    for _ in 0..200 {
        let n = Nvidia::open().unwrap();
        println!("{:?}", n.load());
        assert!(n.load().is_some_and(|v| (0.0..=1.0).contains(&v)));
    }
}

/// How long each engine of a card has been running, in units of 100 ns. Opens nothing, so there is nothing to close.
fn running(card: LUID) -> Option<Vec<i64>> {
    let ask = |kind, node| unsafe {
        let mut q = D3DKMT_QUERYSTATISTICS { Type: kind, AdapterLuid: card, ..Default::default() };
        q.Anonymous.QueryNode = D3DKMT_QUERYSTATISTICS_QUERY_NODE { NodeId: node };
        // The answer comes in the same place.
        D3DKMTQueryStatistics(&raw mut q).is_ok().then_some(q.QueryResult)
    };
    let nodes = unsafe { ask(D3DKMT_QUERYSTATISTICS_ADAPTER, 0)?.AdapterInformation.NodeCount };
    let times: Vec<i64> = (0..nodes.min(64)).map(|n| Some(unsafe { ask(D3DKMT_QUERYSTATISTICS_NODE, n)?.NodeInformation.GlobalInformation.RunningTime })).collect::<Option<_>>()?;
    // A card that never did anything is one that does not tell.
    times.iter().any(|t| *t > 0).then_some(times)
}
fn busiest(was: &[i64], now: &[i64], time: Duration) -> f32 {
    let most = was.iter().zip(now).map(|(a, b)| b.saturating_sub(*a)).max().unwrap_or(0).max(0);
    (most as f64 / (time.as_nanos() as f64 / 100.0).max(1.0)).min(1.0) as f32
}
#[test]
fn the_busiest_engine_counts() {
    let second = Duration::from_secs(1);
    assert_eq!(busiest(&[0, 100, 5], &[2_500_000, 5_000_100, 5], second), 0.5);
    assert_eq!(busiest(&[0], &[99_000_000], second), 1.0);
    // The driver was started again.
    assert_eq!(busiest(&[900], &[10], second), 0.0);
    assert_eq!(busiest(&[], &[], second), 0.0);
}

#[derive(Default)]
struct Counted {
    query: PDH_HQUERY,
    counter: PDH_HCOUNTER,
    adapter: Option<Adapter>,
    misses: u8,
    /// Looks to let pass before asking for the adapters again: that is not cheap.
    rest: u8,
}

impl Drop for Counted {
    fn drop(&mut self) {
        if !self.query.0.is_null() {
            unsafe {
                PdhCloseQuery(self.query);
            }
        }
    }
}

impl Counted {
    /// The busiest engine of the card with the most memory of its own, 0–1. Needs two looks before it knows.
    fn load(&mut self) -> Option<f32> {
        let (seen, samples) = self.read()?;
        if self.adapter.is_none() {
            if self.rest > 0 {
                self.rest -= 1;
                return None;
            }
            self.adapter = choose(adapters(), &samples);
            if self.adapter.is_none() {
                self.rest = 15;
            }
            // The next look takes only what is of this card.
            return None;
        }
        if seen == 0 {
            self.misses += 1;
            if self.misses >= 3 {
                self.adapter = None;
                self.misses = 0;
            }
            return None;
        }
        self.misses = 0;
        // Nothing but idle engines leaves nothing here.
        Some(engines(samples.into_iter()).first().map_or(0.0, |x| x.1))
    }

    /// How many engines there are, and those at work. Every program has a dozen, nearly all of them idle.
    fn read(&mut self) -> Option<(usize, Vec<(String, f64)>)> {
        unsafe {
            if self.query.0.is_null() {
                if PdhOpenQueryW(PCWSTR::null(), 0, &mut self.query) != 0 {
                    return None;
                }
                if PdhAddEnglishCounterW(self.query, w!(r"\GPU Engine(*)\Utilization Percentage"), 0, &mut self.counter) != 0 {
                    *self = Self::default();
                    return None;
                }
            }
            if PdhCollectQueryData(self.query) != 0 {
                *self = Self::default();
                return None;
            }
            values(self.counter, self.adapter.as_ref())
        }
    }
}

fn values(counter: PDH_HCOUNTER, of: Option<&Adapter>) -> Option<(usize, Vec<(String, f64)>)> {
    if counter.0.is_null() {
        return None;
    }
    unsafe {
        let (mut bytes, mut count) = (0, 0);
        if PdhGetFormattedCounterArrayW(counter, PDH_FMT_DOUBLE, &mut bytes, &mut count, None) != PDH_MORE_DATA {
            return None;
        }
        // PDH stores the names after the aligned array in this same buffer.
        let mut items = vec![PDH_FMT_COUNTERVALUE_ITEM_W::default(); (bytes as usize).div_ceil(size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>())];
        if PdhGetFormattedCounterArrayW(counter, PDH_FMT_DOUBLE, &mut bytes, &mut count, Some(items.as_mut_ptr())) != 0 {
            return None;
        }
        let mut seen = 0;
        let mut out = vec![];
        for item in items.get(..count as usize)? {
            if item.FmtValue.CStatus > 1 || item.szName.is_null() {
                continue;
            }
            let value = item.FmtValue.Anonymous.doubleValue;
            match of {
                None => out.push((item.szName.to_string().ok()?, value)),
                Some(a) if a.owns(item.szName.as_wide()) => {
                    seen += 1;
                    if value > 0.0 {
                        out.push((item.szName.to_string().ok()?, value));
                    }
                }
                Some(_) => {}
            }
        }
        Some((seen, out))
    }
}

// Sum processes on the same hardware engine, then take the busiest engine per type.
fn engines(samples: impl Iterator<Item = (String, f64)>) -> Vec<(String, f32)> {
    let mut totals = HashMap::new();
    for (name, value) in samples {
        if !value.is_finite() || value < 0.0 {
            continue;
        }
        if let Some((_, engine)) = name.split_once("_luid_") {
            *totals.entry(engine.to_owned()).or_insert(0.0) += value;
        }
    }
    let mut types = HashMap::new();
    for (engine, value) in totals {
        if let Some((_, kind)) = engine.split_once("_engtype_") {
            let peak = types.entry(kind.replace('_', " ")).or_insert(0.0f32);
            *peak = peak.max((value as f32 / 100.0).min(1.0));
        }
    }
    let mut sorted: Vec<_> = types.into_iter().collect();
    sorted.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    sorted
}

#[derive(Default)]
struct Adapter {
    luid: LUID,
    nvidia: bool,
    id: String,
    total: u64,
    software: bool,
}
impl Adapter {
    /// Whether a counter such as `pid_1_luid_0x0_0x1_phys_0_eng_0_engtype_3D` is of this card. Nothing is allocated for the many that are not.
    fn owns(&self, name: &[u16]) -> bool {
        let find = |hay: &[u16], what: &str| hay.windows(what.len()).position(|w| w.iter().zip(what.bytes()).all(|(a, b)| *a == b as u16));
        let Some(at) = find(name, "_luid_") else { return false };
        let rest = &name[at + 6..];
        let Some(end) = find(rest, "_eng_") else { return false };
        end == self.id.len() && rest[..end].iter().zip(self.id.bytes()).all(|(a, b)| u8::try_from(*a).is_ok_and(|a| a.eq_ignore_ascii_case(&b)))
    }
}

fn adapters() -> Vec<Adapter> {
    let mut list = Vec::new();
    unsafe {
        let Ok(factory) = CreateDXGIFactory1::<IDXGIFactory1>() else { return list };
        while let Ok(a) = factory.EnumAdapters1(list.len() as u32) {
            let Ok(d) = a.GetDesc1() else { break };
            let luid = d.AdapterLuid;
            list.push(Adapter {
                luid,
                nvidia: d.VendorId == 0x10de,
                id: format!("0x{:08X}_0x{:08X}", luid.HighPart as u32, luid.LowPart),
                total: d.DedicatedVideoMemory as u64,
                software: d.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0 || (d.VendorId == 0x1414 && d.DeviceId == 0x8c),
            });
        }
    }
    list
}

// Device selection must not depend on instantaneous load, even at idle.
fn choose(devices: Vec<Adapter>, samples: &[(String, f64)]) -> Option<Adapter> {
    devices
        .into_iter()
        .filter(|d| !d.software)
        .filter_map(|mut d| {
            let index = samples
                .iter()
                .filter_map(|(name, _)| {
                    let (id, rest) = name.split_once("_luid_")?.1.split_once("_phys_")?;
                    if !id.eq_ignore_ascii_case(&d.id) {
                        return None;
                    }
                    rest.split_once("_eng_")?.0.parse::<u32>().ok()
                })
                .min()?;
            d.id.push_str(&format!("_phys_{index}"));
            Some(d)
        })
        .max_by_key(|d| d.total)
}

#[test]
fn separate_adapters_and_parallel_engines() {
    let data = [
        ("pid_1_luid_a_phys_0_eng_0_engtype_3D", 35.),
        ("pid_2_luid_a_phys_0_eng_0_engtype_3D", 40.),
        ("pid_1_luid_b_phys_0_eng_0_engtype_3D", 60.),
        ("pid_1_luid_a_phys_0_eng_1_engtype_Copy", 12.),
        ("invalid", 99.),
    ];
    assert_eq!(engines(data.into_iter().map(|(k, v)| (k.into(), v))), vec![("3D".into(), 0.75), ("Copy".into(), 0.12)]);
}

#[test]
fn counters_belong_to_one_card() {
    let a = Adapter { id: "0x00000000_0x0000ABCD_phys_0".into(), ..Default::default() };
    let owns = |s: &str| a.owns(&s.encode_utf16().collect::<Vec<_>>());
    assert!(owns("pid_1_luid_0x00000000_0x0000abcd_phys_0_eng_3_engtype_3D"));
    assert!(!owns("pid_1_luid_0x00000000_0x0000ABCD_phys_1_eng_3_engtype_3D"));
    assert!(!owns("pid_1_luid_0x00000000_0x0000ABCE_phys_0_eng_3_engtype_3D"));
    assert!(!owns("pid_1_luid_") && !owns(""));
}

#[test]
fn software_renderer_never_displaces_hardware() {
    for load in [0., 1., 100.] {
        let devices = vec![
            Adapter { id: "basic".into(), total: u64::MAX, software: true, ..Default::default() },
            Adapter { id: "integrated".into(), total: 1, ..Default::default() },
            Adapter { id: "discrete".into(), total: 8, ..Default::default() },
        ];
        let rows = vec![
            ("pid_1_luid_basic_phys_0_eng_0_engtype_3D".into(), 100.),
            ("pid_2_luid_integrated_phys_0_eng_0_engtype_3D".into(), 80.),
            ("pid_3_luid_discrete_phys_1_eng_0_engtype_3D".into(), load),
        ];
        let chosen = choose(devices, &rows).unwrap();
        assert_eq!(chosen.id, "discrete_phys_1");
        assert_eq!(engines(rows.into_iter().filter(|(n, _)| chosen.owns(&n.encode_utf16().collect::<Vec<_>>())))[0].1, load as f32 / 100.);
    }
}
