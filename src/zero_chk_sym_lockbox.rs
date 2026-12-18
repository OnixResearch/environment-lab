// Reference evaluators intentionally mirror `not (...)` boolean syntax from prompt specs.
#![allow(clippy::nonminimal_bool)]

//! Independent single-use blind external lockbox (`envlab-zero-chk-sym-lockbox-v1`) for
//! evaluating Wave X5 Zero-Check Symmetric Dual-Language Differential Consensus & Repair
//! (`Rust-DSL` with `&&`/`||`/`!` <-> Sandboxed Pure-Integer Python-Subset AST) on live
//! `Inkling-2-Mini` with **ZERO public checks in any prompt (`public_checks_per_prompt = 0`)**.
//!
//! Pure Rust, zero external dependencies, `#![forbid(unsafe_code)]` (crate-wide).
//!
//! Lockbox structure (`4` cohorts x `8` tasks = `32` strictly stripped blind tasks):
//! - `4` brand-new stateful + compound-boolean (`&&`/`||`/`!`) families x `8` instances
//!   (`2` per family per cohort, deterministically shuffled per cohort), `0%` overlap with
//!   Waves V, W, X1, X3, or X4:
//!   1. `zchk_thermal_reactor_governor` (8 params, 2 coupled registers, `&&` / `||` interlocks)
//!   2. `zchk_grid_battery_dispatch` (9 params, 3 coupled registers, `&&` / `||` + nested dispatch)
//!   3. `zchk_packet_token_shaper` (9 params, 3 coupled registers, `&&` / `!()` / `||` shaper)
//!   4. `zchk_orbital_relay_window` (8 params, 4 coupled registers, `(A || B) && C` + `&& !()`)
//!
//! Public tasks expose ONLY `task_id` (`zchk_sym_v1_c{c}_e{e:02}`), `cohort_index`,
//! `episode_index`, self-contained natural-language `prompt` (with **ZERO worked examples /
//! ZERO `Public check` lines**, verified programmatically!), and `expected: {}`.
//! Sealed contracts hold independent ground-truth answers and family identities for independent
//! aggregate-only grading (supporting integer answers OR fail-closed `null` abstentions,
//! precision-on-accepted, false-consensus count, exact stratified 1-sided permutation & McNemar
//! tests, signed receipt/verdict digests, and strict single-use `rc = 1` replay refusal).

use crate::json::{parse_bounded_bytes, JsonValue, ParseLimits};
use crate::json::{req_bool, req_i64, req_nonneg_f64, req_str, req_u64, req_usize};
use crate::rsi::{LockboxConsumptionReceipt, LockboxLedger};
use crate::sha256::sha256_hex;
use crate::stats::{
    binom_upper_tail_half, evaluate_paired_cohorts, stratified_exact_convolution,
    CohortPairedSummary, PairedCounts,
};
use std::collections::{BTreeMap, BTreeSet};

pub const ZERO_CHK_SYM_LOCKBOX_ID: &str = "envlab-zero-chk-sym-lockbox-v1";
pub const ZERO_CHK_SYM_LOCKBOX_ID_V2: &str = "envlab-zero-chk-sym-lockbox-v2";
pub const ZERO_CHK_SYM_LOCKBOX_ID_V3: &str = "envlab-zero-chk-sym-lockbox-v3";
pub const ZERO_CHK_SYM_LOCKBOX_ID_V4: &str = "envlab-zero-chk-sym-lockbox-v4";
pub const ZERO_CHK_SYM_LOCKBOX_ID_V5: &str = "envlab-zero-chk-sym-lockbox-v5";
pub const ZERO_CHK_SYM_LOCKBOX_ID_V6: &str = "envlab-zero-chk-sym-lockbox-v6";
pub const ZERO_CHK_SYM_LOCKBOX_ID_V7: &str = "envlab-zero-chk-sym-lockbox-v7";
pub const ZERO_CHK_SYM_MANIFEST_SCHEMA: &str = "environment-lab.zero-chk-sym-manifest.v1";
pub const ZERO_CHK_SYM_PUBLIC_SCHEMA: &str = "environment-lab.zero-chk-sym-public-tasks.v1";
pub const ZERO_CHK_SYM_SEALED_SCHEMA: &str = "environment-lab.zero-chk-sym-sealed-contracts.v1";
pub const ZERO_CHK_SYM_EXPORT_RECEIPT_SCHEMA: &str =
    "environment-lab.zero-chk-sym-export-receipt.v1";
pub const ZERO_CHK_SYM_SUBMISSION_SCHEMA: &str = "environment-lab.zero-chk-sym-submission.v1";
pub const ZERO_CHK_SYM_VERDICT_SCHEMA: &str = "environment-lab.zero-chk-sym-verdict.v1";
pub const ZERO_CHK_SYM_RECEIPT_SCHEMA: &str = "environment-lab.zero-chk-sym-receipt.v1";

pub const COHORT_COUNT: usize = 4;
pub const EPISODES_PER_COHORT: usize = 8;
pub const TOTAL_EPISODES: usize = COHORT_COUNT * EPISODES_PER_COHORT; // 32
pub const PUBLIC_CHECKS_PER_PROMPT: usize = 0;
pub const LOCKBOX_SEED_V1: u64 = 0xE17B_2026_1128_7001;
pub const LOCKBOX_SEED_V2: u64 = 0xE17B_2026_1128_7002;
pub const LOCKBOX_SEED_V3: u64 = 0xE17B_2026_1128_7003;
pub const LOCKBOX_SEED_V4: u64 = 0xE17B_2026_1128_7004;
pub const LOCKBOX_SEED_V5: u64 = 0xE17B_2026_1128_7005;
pub const LOCKBOX_SEED_V6: u64 = 0xE17B_2026_1129_7006;
pub const LOCKBOX_SEED_V7: u64 = 0xE17B_2026_1129_7007;

pub const FAMILY_THERMAL_REACTOR: &str = "zchk_thermal_reactor_governor";
pub const FAMILY_GRID_BATTERY: &str = "zchk_grid_battery_dispatch";
pub const FAMILY_PACKET_SHAPER: &str = "zchk_packet_token_shaper";
pub const FAMILY_ORBITAL_RELAY: &str = "zchk_orbital_relay_window";

pub const ALL_FAMILIES: [&str; 4] = [
    FAMILY_THERMAL_REACTOR,
    FAMILY_GRID_BATTERY,
    FAMILY_PACKET_SHAPER,
    FAMILY_ORBITAL_RELAY,
];

pub const FAMILY_V2_CRYO_PUMP: &str = "zchk_v2_cryo_pump_regulator";
pub const FAMILY_V2_HYDRO_RESERVOIR: &str = "zchk_v2_hydro_reservoir_dispatch";
pub const FAMILY_V2_FREIGHT_YARD: &str = "zchk_v2_freight_yard_scheduler";
pub const FAMILY_V2_MESH_BEACON: &str = "zchk_v2_mesh_beacon_allocator";

pub const ALL_FAMILIES_V2: [&str; 4] = [
    FAMILY_V2_CRYO_PUMP,
    FAMILY_V2_HYDRO_RESERVOIR,
    FAMILY_V2_FREIGHT_YARD,
    FAMILY_V2_MESH_BEACON,
];

pub const FAMILY_V3_THERMAL_STORAGE: &str = "zchk_v3_thermal_storage_dispatch";
pub const FAMILY_V3_ORBITAL_POWER_BUS: &str = "zchk_v3_orbital_power_bus_dispatch";
pub const FAMILY_V3_SUBSEA_VALVE: &str = "zchk_v3_subsea_valve_controller";
pub const FAMILY_V3_MICROGRID_FEEDER: &str = "zchk_v3_microgrid_feeder_router";

pub const ALL_FAMILIES_V3: [&str; 4] = [
    FAMILY_V3_THERMAL_STORAGE,
    FAMILY_V3_ORBITAL_POWER_BUS,
    FAMILY_V3_SUBSEA_VALVE,
    FAMILY_V3_MICROGRID_FEEDER,
];

pub const FAMILY_V4_LUNAR_CRYO_BUS: &str = "zchk_v4_lunar_cryo_bus_dispatch";
pub const FAMILY_V4_GEOTHERMAL_STEAM: &str = "zchk_v4_geothermal_steam_manifold";
pub const FAMILY_V4_SATELLITE_BAND: &str = "zchk_v4_satellite_band_scheduler";
pub const FAMILY_V4_FUSION_MAGNET: &str = "zchk_v4_fusion_magnet_balancer";

pub const ALL_FAMILIES_V4: [&str; 4] = [
    FAMILY_V4_LUNAR_CRYO_BUS,
    FAMILY_V4_GEOTHERMAL_STEAM,
    FAMILY_V4_SATELLITE_BAND,
    FAMILY_V4_FUSION_MAGNET,
];

pub const FAMILY_V5_DEEPSEA_DESAL: &str = "zchk_v5_deepsea_desalination_dispatch";
pub const FAMILY_V5_SOLAR_KILN: &str = "zchk_v5_solar_kiln_thermal_bank";
pub const FAMILY_V5_RAIL_FREIGHT: &str = "zchk_v5_rail_freight_allocator";
pub const FAMILY_V5_PLASMA_COIL: &str = "zchk_v5_plasma_coil_stabilizer";

pub const ALL_FAMILIES_V5: [&str; 4] = [
    FAMILY_V5_DEEPSEA_DESAL,
    FAMILY_V5_SOLAR_KILN,
    FAMILY_V5_RAIL_FREIGHT,
    FAMILY_V5_PLASMA_COIL,
];

pub const FAMILY_V6_TIDAL_TURBINE: &str = "zchk_v6_tidal_turbine_governor";
pub const FAMILY_V6_BIOREACTOR_FEED: &str = "zchk_v6_bioreactor_feed_controller";
pub const FAMILY_V6_PORT_CRANE: &str = "zchk_v6_port_crane_berth_scheduler";
pub const FAMILY_V6_QUANTUM_CRYO: &str = "zchk_v6_quantum_cryocooler_balancer";

pub const ALL_FAMILIES_V6: [&str; 4] = [
    FAMILY_V6_TIDAL_TURBINE,
    FAMILY_V6_BIOREACTOR_FEED,
    FAMILY_V6_PORT_CRANE,
    FAMILY_V6_QUANTUM_CRYO,
];

pub const FAMILY_V7_MAGLEV_FLUX: &str = "zchk_v7_maglev_flux_damper";
pub const FAMILY_V7_OPTICAL_RING: &str = "zchk_v7_optical_ring_scheduler";
pub const FAMILY_V7_CRYO_CASCADE: &str = "zchk_v7_cryo_isotope_cascade";
pub const FAMILY_V7_ORBITAL_SWARM: &str = "zchk_v7_orbital_swarm_ledger";

pub const ALL_FAMILIES_V7: [&str; 4] = [
    FAMILY_V7_MAGLEV_FLUX,
    FAMILY_V7_OPTICAL_RING,
    FAMILY_V7_CRYO_CASCADE,
    FAMILY_V7_ORBITAL_SWARM,
];

pub fn families_for_lockbox(lockbox_id: &str) -> [&'static str; 4] {
    if lockbox_id == ZERO_CHK_SYM_LOCKBOX_ID_V7 {
        ALL_FAMILIES_V7
    } else if lockbox_id == ZERO_CHK_SYM_LOCKBOX_ID_V6 {
        ALL_FAMILIES_V6
    } else if lockbox_id == ZERO_CHK_SYM_LOCKBOX_ID_V5 {
        ALL_FAMILIES_V5
    } else if lockbox_id == ZERO_CHK_SYM_LOCKBOX_ID_V4 {
        ALL_FAMILIES_V4
    } else if lockbox_id == ZERO_CHK_SYM_LOCKBOX_ID_V3 {
        ALL_FAMILIES_V3
    } else if lockbox_id == ZERO_CHK_SYM_LOCKBOX_ID_V2 {
        ALL_FAMILIES_V2
    } else {
        ALL_FAMILIES
    }
}

// ---------------------------------------------------------------------------
// Deterministic Local SplitMix64 RNG (independent of rsi-lab seeds)
// ---------------------------------------------------------------------------

struct Rng64(u64);

impl Rng64 {
    fn new(seed: u64) -> Self {
        Self(seed)
    }

    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn range_i64(&mut self, lo: i64, hi_inclusive: i64) -> i64 {
        debug_assert!(lo <= hi_inclusive);
        let span = (hi_inclusive - lo) as u64 + 1;
        lo + (self.next_u64() % span) as i64
    }

    fn shuffle<T>(&mut self, xs: &mut [T]) {
        for i in (1..xs.len()).rev() {
            let j = (self.next_u64() as usize) % (i + 1);
            xs.swap(i, j);
        }
    }
}

// ---------------------------------------------------------------------------
// Independent Reference Evaluators (Pure Non-Negative Integer Arithmetic)
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
pub fn eval_thermal_reactor_governor(
    temp0: i64,
    coolant0: i64,
    steps: i64,
    hi_temp: i64,
    lo_cool: i64,
    boost: i64,
    drain: i64,
    cap: i64,
) -> i64 {
    let mut t = temp0;
    let mut c = coolant0;
    for i in 0..steps {
        if t >= hi_temp && c >= lo_cool {
            let cool = c.min(lo_cool + (t - hi_temp) / 3);
            t = (t - cool - drain).max(0);
            c -= cool;
        } else if t >= hi_temp || c < lo_cool {
            t = (t + boost / 2).min(cap);
            c = (c + lo_cool + (i % 4) * 5).min(cap);
        } else {
            t = (t + boost + (c % 9)).min(cap);
            c = (c - drain / 2).max(0);
        }
    }
    if t < hi_temp && c >= lo_cool {
        t + c * 2
    } else if t >= hi_temp && c < lo_cool {
        (t - c).max(0)
    } else {
        t + c
    }
}

#[allow(clippy::too_many_arguments)]
pub fn eval_grid_battery_dispatch(
    charge0: i64,
    load0: i64,
    steps: i64,
    low_soc: i64,
    high_soc: i64,
    solar: i64,
    tariff: i64,
    penalty: i64,
    max_cap: i64,
) -> i64 {
    let mut soc = charge0;
    let mut ld = load0;
    let mut cost = 0i64;
    for i in 0..steps {
        let gen = solar + (i % 3) * 15;
        if soc >= high_soc && gen >= ld {
            let surplus = gen - ld;
            soc = (soc + surplus / 4).min(max_cap);
            cost = (cost - surplus / 2).max(0);
        } else if soc < low_soc || ld > gen + soc {
            let need = (ld - gen).max(0);
            cost += (need * tariff) / 10 + penalty;
            soc = (soc + low_soc / 2).min(max_cap);
        } else if gen >= ld {
            soc = (soc + gen - ld).min(max_cap);
        } else {
            let draw = soc.min(ld - gen);
            soc -= draw;
            cost += ((ld - gen - draw) * tariff) / 10;
        }
        ld = (ld + (soc % 13) - 6).max(10);
    }
    if soc >= low_soc && cost <= penalty * 3 {
        soc * 2 + penalty * 2 - cost / 2
    } else {
        soc + max_cap / 4 + cost / 3
    }
}

#[allow(clippy::too_many_arguments)]
pub fn eval_packet_token_shaper(
    tokens0: i64,
    backlog0: i64,
    steps: i64,
    burst_cap: i64,
    refill: i64,
    min_tok: i64,
    drop_lim: i64,
    weight_q: i64,
    bonus: i64,
) -> i64 {
    let mut tok = tokens0;
    let mut q = backlog0;
    let mut sent = 0i64;
    for i in 0..steps {
        let arr = (i * 7 + q) % 25 + 10;
        tok = (tok + refill).min(burst_cap);
        q += arr;
        if tok >= min_tok && !(q < min_tok) {
            let tx = tok.min(q.min(burst_cap / 2));
            tok -= tx;
            q -= tx;
            sent += tx;
        } else if q > drop_lim || tok == 0 {
            let drop_amt = q / 4 + 5;
            q = (q - drop_amt).max(0);
        } else {
            let tx = tok.min(q.min(refill / 2));
            tok -= tx;
            q -= tx;
            sent += tx;
        }
    }
    if q <= drop_lim && sent >= burst_cap {
        sent + tok + bonus
    } else if q > drop_lim || sent == 0 {
        sent + (q * weight_q) / 10 + tok / 3
    } else {
        sent + tok / 2
    }
}

#[allow(clippy::too_many_arguments)]
pub fn eval_orbital_relay_window(
    fuel0: i64,
    data0: i64,
    steps: i64,
    min_fuel: i64,
    tx_rate: i64,
    harvest: i64,
    link_mod: i64,
    shield_cap: i64,
) -> i64 {
    let mut fuel = fuel0;
    let mut buf = data0;
    let mut downlinked = 0i64;
    let mut streak = 0i64;
    for i in 0..steps {
        buf = (buf + harvest + (i % 5) * 4).min(shield_cap * 3);
        let window_open = (i + fuel) % link_mod;
        if (window_open == 0 || streak >= 2) && fuel >= min_fuel {
            let tx = buf.min(tx_rate + streak * 6);
            buf -= tx;
            downlinked += tx;
            fuel = (fuel - min_fuel / 2 - 4).max(0);
            streak += 1;
        } else if fuel < min_fuel && !(buf == 0) {
            fuel = (fuel + min_fuel + 8).min(shield_cap);
            let trickle = buf.min(tx_rate / 4);
            buf -= trickle;
            downlinked += trickle;
            streak = 0;
        } else {
            fuel = (fuel + min_fuel / 3 + 5).min(shield_cap);
            streak = 0;
        }
    }
    if fuel >= min_fuel && buf <= tx_rate {
        downlinked * 2 + fuel
    } else if downlinked >= shield_cap || streak >= 2 {
        downlinked + fuel / 2 + buf / 5
    } else {
        downlinked + fuel + buf / 4
    }
}

// ---------------------------------------------------------------------------
// Independent Reference Evaluators — Lockbox v2 (100% Disjoint From v1)
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
pub fn eval_v2_cryo_pump_regulator(
    press0: i64,
    flow0: i64,
    steps: i64,
    hi_press: i64,
    lo_flow: i64,
    surge: i64,
    vent: i64,
    max_press: i64,
) -> i64 {
    let mut p = press0;
    let mut f = flow0;
    for i in 0..steps {
        if p >= hi_press && f >= lo_flow {
            let relief = f.min(lo_flow + (p - hi_press) / 4);
            p = (p - relief - vent).max(0);
            f -= relief;
        } else if p >= hi_press || f < lo_flow {
            p = (p + surge / 3).min(max_press);
            f = (f + lo_flow + (i % 5) * 4).min(max_press);
        } else {
            p = (p + surge + (f % 11)).min(max_press);
            f = (f - vent / 2).max(0);
        }
    }
    if p < hi_press && f >= lo_flow {
        p * 2 + f
    } else if p >= hi_press && f < lo_flow {
        (p - f).max(0) + lo_flow
    } else {
        p + f + (p % 7)
    }
}

#[allow(clippy::too_many_arguments)]
pub fn eval_v2_hydro_reservoir_dispatch(
    vol0: i64,
    demand0: i64,
    steps: i64,
    min_vol: i64,
    flood_vol: i64,
    inflow: i64,
    rate: i64,
    fine: i64,
    cap_vol: i64,
) -> i64 {
    let mut v = vol0;
    let mut d = demand0;
    let mut fee = 0i64;
    for i in 0..steps {
        let rain = inflow + (i % 4) * 12;
        if v >= flood_vol && rain >= d {
            let excess = rain - d;
            v = (v + excess / 5).min(cap_vol);
            fee = (fee - excess / 3).max(0);
        } else if v < min_vol || d > rain + v {
            let shortfall = (d - rain).max(0);
            fee += (shortfall * rate) / 8 + fine;
            v = (v + min_vol / 2).min(cap_vol);
        } else if rain >= d {
            v = (v + rain - d).min(cap_vol);
        } else {
            let release = v.min(d - rain);
            v -= release;
            fee += ((d - rain - release) * rate) / 8;
        }
        d = (d + (v % 11) - 5).max(15);
    }
    if v >= min_vol && fee <= fine * 2 {
        v * 2 + fine * 3 - v.min(fee / 2)
    } else {
        v + cap_vol / 5 + fee / 4
    }
}

#[allow(clippy::too_many_arguments)]
pub fn eval_v2_freight_yard_scheduler(
    cranes0: i64,
    cars0: i64,
    steps: i64,
    yard_cap: i64,
    shift_add: i64,
    min_cranes: i64,
    spill_lim: i64,
    hold_wt: i64,
    reward: i64,
) -> i64 {
    let mut cr = cranes0;
    let mut cars = cars0;
    let mut shipped = 0i64;
    for i in 0..steps {
        let incoming = (i * 9 + cars) % 23 + 12;
        cr = (cr + shift_add).min(yard_cap);
        cars += incoming;
        if cr >= min_cranes && !(cars < min_cranes) {
            let moved = cr.min(cars.min(yard_cap / 3));
            cr -= moved;
            cars -= moved;
            shipped += moved;
        } else if cars > spill_lim || cr == 0 {
            let divert = cars / 5 + 6;
            cars = (cars - divert).max(0);
        } else {
            let moved = cr.min(cars.min(shift_add / 2));
            cr -= moved;
            cars -= moved;
            shipped += moved;
        }
    }
    if cars <= spill_lim && shipped >= yard_cap {
        shipped + cr * 2 + reward
    } else if cars > spill_lim || shipped == 0 {
        shipped + (cars * hold_wt) / 12 + cr / 2
    } else {
        shipped + cr / 3 + reward / 2
    }
}

#[allow(clippy::too_many_arguments)]
pub fn eval_v2_mesh_beacon_allocator(
    cell0: i64,
    backlog0: i64,
    steps: i64,
    min_cell: i64,
    bw_rate: i64,
    ingest: i64,
    slot_mod: i64,
    pack_cap: i64,
) -> i64 {
    let mut cell = cell0;
    let mut pkt = backlog0;
    let mut delivered = 0i64;
    let mut combo = 0i64;
    for i in 0..steps {
        pkt = (pkt + ingest + (i % 6) * 5).min(pack_cap * 3);
        let phase = (i + cell) % slot_mod;
        if (phase == 0 || combo >= 2) && cell >= min_cell {
            let sent = pkt.min(bw_rate + combo * 8);
            pkt -= sent;
            delivered += sent;
            cell = (cell - min_cell / 2 - 5).max(0);
            combo += 1;
        } else if cell < min_cell && !(pkt == 0) {
            cell = (cell + min_cell + 9).min(pack_cap);
            let drip = pkt.min(bw_rate / 5);
            pkt -= drip;
            delivered += drip;
            combo = 0;
        } else {
            cell = (cell + min_cell / 4 + 6).min(pack_cap);
            combo = 0;
        }
    }
    if cell >= min_cell && pkt <= bw_rate {
        delivered * 2 + cell + combo * 10
    } else if delivered >= pack_cap || combo >= 2 {
        delivered + cell / 3 + pkt / 4
    } else {
        delivered + cell + pkt / 5
    }
}

// ---------------------------------------------------------------------------
// Independent Reference Evaluators — Lockbox v3 (100% Disjoint From v1 & v2)
// Includes TWO deeply nested multi-stage stateful dispatch families!
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
pub fn eval_v3_thermal_storage_dispatch(
    heat0: i64,
    draw0: i64,
    steps: i64,
    low_heat: i64,
    peak_heat: i64,
    intake: i64,
    tariff: i64,
    surcharge: i64,
    max_heat: i64,
) -> i64 {
    let mut h = heat0;
    let mut d = draw0;
    let mut tax = 0i64;
    for i in 0..steps {
        let gain = intake + (i % 4) * 14;
        if h >= peak_heat && gain >= d {
            let extra = gain - d;
            h = (h + extra / 4).min(max_heat);
            tax = (tax - extra / 3).max(0);
        } else if h < low_heat || d > gain + h {
            let gap = (d - gain).max(0);
            tax += (gap * tariff) / 9 + surcharge;
            h = (h + low_heat / 2).min(max_heat);
        } else if gain >= d {
            h = (h + gain - d).min(max_heat);
        } else {
            let pull = h.min(d - gain);
            h -= pull;
            tax += ((d - gain - pull) * tariff) / 9;
        }
        d = (d + (h % 13) - 6).max(18);
    }
    if h >= low_heat && tax <= surcharge * 3 {
        h * 2 + surcharge * 2 - h.min(tax / 2)
    } else {
        h + max_heat / 4 + tax / 3
    }
}

#[allow(clippy::too_many_arguments)]
pub fn eval_v3_orbital_power_bus_dispatch(
    bus0: i64,
    demand0: i64,
    steps: i64,
    floor_bus: i64,
    rail_bus: i64,
    array_gen: i64,
    pen_rate: i64,
    fault_fee: i64,
    cap_bus: i64,
) -> i64 {
    let mut b = bus0;
    let mut w = demand0;
    let mut shed = 0i64;
    for i in 0..steps {
        let pv = array_gen + (i % 5) * 10;
        if b >= rail_bus && pv >= w {
            let spill = pv - w;
            b = (b + spill / 5).min(cap_bus);
            shed = (shed - spill / 4).max(0);
        } else if b < floor_bus || w > pv + b {
            let deficit = (w - pv).max(0);
            shed += (deficit * pen_rate) / 10 + fault_fee;
            b = (b + floor_bus / 2 + 4).min(cap_bus);
        } else if pv >= w {
            b = (b + pv - w).min(cap_bus);
            shed = (shed - (pv - w) / 6).max(0);
        } else {
            let assist = b.min(w - pv);
            b -= assist;
            shed += ((w - pv - assist) * pen_rate) / 10;
        }
        w = (w + (b % 9) - 4).max(20);
    }
    if b >= floor_bus && shed <= fault_fee * 2 {
        b * 2 + fault_fee * 3 - b.min(shed / 2)
    } else if b < floor_bus && shed > fault_fee * 2 {
        b + shed / 2 + floor_bus
    } else {
        b + cap_bus / 5 + shed / 4
    }
}

#[allow(clippy::too_many_arguments)]
pub fn eval_v3_subsea_valve_controller(
    valve0: i64,
    queue0: i64,
    steps: i64,
    max_valve: i64,
    topup: i64,
    min_valve: i64,
    alarm_q: i64,
    pen_wt: i64,
    credit: i64,
) -> i64 {
    let mut vl = valve0;
    let mut q = queue0;
    let mut flushed = 0i64;
    for i in 0..steps {
        let inflow = (i * 11 + q) % 27 + 14;
        vl = (vl + topup).min(max_valve);
        q += inflow;
        if vl >= min_valve && !(q < min_valve) {
            let out = vl.min(q.min(max_valve / 3));
            vl -= out;
            q -= out;
            flushed += out;
        } else if q > alarm_q || vl == 0 {
            let bleed = q / 4 + 7;
            q = (q - bleed).max(0);
        } else {
            let out = vl.min(q.min(topup / 2));
            vl -= out;
            q -= out;
            flushed += out;
        }
    }
    if q <= alarm_q && flushed >= max_valve {
        flushed + vl * 2 + credit
    } else if q > alarm_q || flushed == 0 {
        flushed + (q * pen_wt) / 10 + vl / 2
    } else {
        flushed + vl / 3 + credit / 2
    }
}

#[allow(clippy::too_many_arguments)]
pub fn eval_v3_microgrid_feeder_router(
    cap0: i64,
    jobs0: i64,
    steps: i64,
    min_cap: i64,
    line_rate: i64,
    supply: i64,
    cycle_mod: i64,
    grid_max: i64,
) -> i64 {
    let mut cap = cap0;
    let mut jobs = jobs0;
    let mut routed = 0i64;
    let mut run = 0i64;
    for i in 0..steps {
        jobs = (jobs + supply + (i % 5) * 6).min(grid_max * 3);
        let slot = (i + cap) % cycle_mod;
        if (slot == 0 || run >= 2) && cap >= min_cap {
            let tx = jobs.min(line_rate + run * 7);
            jobs -= tx;
            routed += tx;
            cap = (cap - min_cap / 2 - 4).max(0);
            run += 1;
        } else if cap < min_cap && !(jobs == 0) {
            cap = (cap + min_cap + 10).min(grid_max);
            let trickle = jobs.min(line_rate / 4);
            jobs -= trickle;
            routed += trickle;
            run = 0;
        } else {
            cap = (cap + min_cap / 3 + 5).min(grid_max);
            run = 0;
        }
    }
    if cap >= min_cap && jobs <= line_rate {
        routed * 2 + cap + run * 8
    } else if routed >= grid_max || run >= 2 {
        routed + cap / 3 + jobs / 4
    } else {
        routed + cap + jobs / 5
    }
}

// ---------------------------------------------------------------------------
// Independent Reference Evaluators — Lockbox v4 (100% Disjoint From v1, v2, v3)
// 2 deeply nested multi-priority dispatch/loop families + 2 algebraic/guard
// multi-variable families with crisp 2/4-space nested bullet indentation!
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
pub fn eval_v4_lunar_cryo_bus_dispatch(
    tank0: i64,
    draw0: i64,
    steps: i64,
    low_mark: i64,
    high_mark: i64,
    boil_in: i64,
    rate_k: i64,
    alarm_fee: i64,
    tank_cap: i64,
) -> i64 {
    let mut tk = tank0;
    let mut dr = draw0;
    let mut pen = 0i64;
    for i in 0..steps {
        let boil = boil_in + (i % 4) * 12;
        if tk >= high_mark && boil >= dr {
            let extra = boil - dr;
            tk = (tk + extra / 4).min(tank_cap);
            pen = (pen - extra / 3).max(0);
        } else if tk < low_mark || dr > boil + tk {
            let gap = (dr - boil).max(0);
            pen += (gap * rate_k) / 10 + alarm_fee;
            tk = (tk + low_mark / 2 + 5).min(tank_cap);
        } else if boil >= dr {
            tk = (tk + boil - dr).min(tank_cap);
            pen = (pen - (boil - dr) / 5).max(0);
        } else {
            let tap = tk.min(dr - boil);
            tk -= tap;
            pen += ((dr - boil - tap) * rate_k) / 10;
        }
        dr = (dr + (tk % 11) - 5).max(16);
    }
    if tk >= low_mark && pen <= alarm_fee * 2 {
        tk * 2 + alarm_fee * 3 - tk.min(pen / 2)
    } else if tk < low_mark && pen > alarm_fee * 2 {
        tk + pen / 2 + low_mark
    } else {
        tk + tank_cap / 5 + pen / 4
    }
}

#[allow(clippy::too_many_arguments)]
pub fn eval_v4_geothermal_steam_manifold(
    steam0: i64,
    load0: i64,
    steps: i64,
    min_psi: i64,
    peak_psi: i64,
    vent_in: i64,
    unit_cost: i64,
    fault_pen: i64,
    max_psi: i64,
) -> i64 {
    let mut st = steam0;
    let mut ld = load0;
    let mut cost = 0i64;
    for i in 0..steps {
        let inflow = vent_in + (i % 5) * 9;
        if st >= peak_psi && inflow >= ld {
            let margin = inflow - ld;
            st = (st + margin / 5).min(max_psi);
            cost = (cost - margin / 4).max(0);
        } else if st < min_psi || ld > inflow + st {
            let deficit = (ld - inflow).max(0);
            cost += (deficit * unit_cost) / 8 + fault_pen;
            st = (st + min_psi / 3 + 6).min(max_psi);
        } else if inflow >= ld {
            st = (st + inflow - ld).min(max_psi);
            cost = (cost - (inflow - ld) / 6).max(0);
        } else {
            let draw = st.min(ld - inflow);
            st -= draw;
            cost += ((ld - inflow - draw) * unit_cost) / 8;
        }
        ld = (ld + (st % 13) - 6).max(18);
    }
    if st >= min_psi && cost <= fault_pen * 3 {
        st * 2 + fault_pen * 2 - st.min(cost / 2)
    } else if st < min_psi && cost > fault_pen * 3 {
        st + cost / 3 + min_psi
    } else {
        st + max_psi / 4 + cost / 5
    }
}

#[allow(clippy::too_many_arguments)]
pub fn eval_v4_satellite_band_scheduler(
    quota0: i64,
    backlog0: i64,
    steps: i64,
    band_cap: i64,
    grant: i64,
    min_quota: i64,
    drop_ceil: i64,
    lag_wt: i64,
    bonus: i64,
) -> i64 {
    let mut qt = quota0;
    let mut bg = backlog0;
    let mut sent = 0i64;
    for i in 0..steps {
        let arr = (i * 11 + bg) % 23 + 12;
        qt = (qt + grant).min(band_cap);
        bg += arr;
        if qt >= min_quota && !(bg < min_quota) {
            let tx = qt.min(bg.min(band_cap / 3));
            qt -= tx;
            bg -= tx;
            sent += tx;
        } else if bg > drop_ceil || qt == 0 {
            let shed = bg / 4 + 6;
            bg = (bg - shed).max(0);
        } else {
            let tx = qt.min(bg.min(grant / 2));
            qt -= tx;
            bg -= tx;
            sent += tx;
        }
    }
    if bg <= drop_ceil && sent >= band_cap {
        sent + qt * 2 + bonus
    } else if bg > drop_ceil || sent == 0 {
        sent + (bg * lag_wt) / 10 + qt / 2
    } else {
        sent + qt / 3 + bonus / 2
    }
}

#[allow(clippy::too_many_arguments)]
pub fn eval_v4_fusion_magnet_balancer(
    flux0: i64,
    coil0: i64,
    steps: i64,
    min_flux: i64,
    pulse_lim: i64,
    feed: i64,
    cycle_mod: i64,
    ring_cap: i64,
) -> i64 {
    let mut fl = flux0;
    let mut cl = coil0;
    let mut synced = 0i64;
    let mut streak = 0i64;
    for i in 0..steps {
        cl = (cl + feed + (i % 6) * 5).min(ring_cap * 3);
        let phase = (i + fl) % cycle_mod;
        if (phase == 0 || streak >= 2) && fl >= min_flux {
            let tx = cl.min(pulse_lim + streak * 7);
            cl -= tx;
            synced += tx;
            fl = (fl - min_flux / 2 - 4).max(0);
            streak += 1;
        } else if fl < min_flux && !(cl == 0) {
            fl = (fl + min_flux + 9).min(ring_cap);
            let drip = cl.min(pulse_lim / 4);
            cl -= drip;
            synced += drip;
            streak = 0;
        } else {
            fl = (fl + min_flux / 3 + 5).min(ring_cap);
            streak = 0;
        }
    }
    if fl >= min_flux && cl <= pulse_lim {
        synced * 2 + fl + streak * 9
    } else if synced >= ring_cap || streak >= 2 {
        synced + fl / 3 + cl / 4
    } else {
        synced + fl + cl / 5
    }
}

// ---------------------------------------------------------------------------
// Independent Reference Evaluators — Lockbox v5 (100% Disjoint From v1..v4)
// Wave E4: 2 deeply nested multi-priority dispatch families + 2 algebraic/guard
// multi-variable families (including 4-register plasma_coil_stabilizer) with
// crisp 2/4-space nested bullet indentation.
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
pub fn eval_v5_deepsea_desalination_dispatch(
    brine0: i64,
    demand0: i64,
    steps: i64,
    low_res: i64,
    peak_res: i64,
    intake_base: i64,
    rate_k: i64,
    fault_fee: i64,
    tank_max: i64,
) -> i64 {
    let mut res = brine0;
    let mut dm = demand0;
    let mut pen = 0i64;
    for i in 0..steps {
        let feed = intake_base + (i % 4) * 11;
        if res >= peak_res && feed >= dm {
            let surplus = feed - dm;
            res = (res + surplus / 4).min(tank_max);
            pen = (pen - surplus / 3).max(0);
        } else if res < low_res || dm > feed + res {
            let gap = (dm - feed).max(0);
            pen += (gap * rate_k) / 9 + fault_fee;
            res = (res + low_res / 2 + 4).min(tank_max);
        } else if feed >= dm {
            res = (res + feed - dm).min(tank_max);
            pen = (pen - (feed - dm) / 5).max(0);
        } else {
            let pull = res.min(dm - feed);
            res -= pull;
            pen += ((dm - feed - pull) * rate_k) / 9;
        }
        dm = (dm + (res % 12) - 5).max(14);
    }
    if res >= low_res && pen <= fault_fee * 2 {
        res * 2 + fault_fee * 3 - res.min(pen / 2)
    } else if res < low_res && pen > fault_fee * 2 {
        res + pen / 2 + low_res
    } else {
        res + tank_max / 5 + pen / 4
    }
}

#[allow(clippy::too_many_arguments)]
pub fn eval_v5_solar_kiln_thermal_bank(
    bank0: i64,
    load0: i64,
    steps: i64,
    floor_b: i64,
    rail_b: i64,
    flux_in: i64,
    unit_pen: i64,
    trip_fee: i64,
    cap_b: i64,
) -> i64 {
    let mut bk = bank0;
    let mut ld = load0;
    let mut cost = 0i64;
    for i in 0..steps {
        let heat = flux_in + (i % 5) * 8;
        if bk >= rail_b && heat >= ld {
            let margin = heat - ld;
            bk = (bk + margin / 5).min(cap_b);
            cost = (cost - margin / 4).max(0);
        } else if bk < floor_b || ld > heat + bk {
            let deficit = (ld - heat).max(0);
            cost += (deficit * unit_pen) / 8 + trip_fee;
            bk = (bk + floor_b / 3 + 7).min(cap_b);
        } else if heat >= ld {
            bk = (bk + heat - ld).min(cap_b);
            cost = (cost - (heat - ld) / 6).max(0);
        } else {
            let draw = bk.min(ld - heat);
            bk -= draw;
            cost += ((ld - heat - draw) * unit_pen) / 8;
        }
        ld = (ld + (bk % 10) - 4).max(16);
    }
    if bk >= floor_b && cost <= trip_fee * 3 {
        bk * 2 + trip_fee * 2 - bk.min(cost / 2)
    } else if bk < floor_b && cost > trip_fee * 3 {
        bk + cost / 3 + floor_b
    } else {
        bk + cap_b / 4 + cost / 5
    }
}

#[allow(clippy::too_many_arguments)]
pub fn eval_v5_rail_freight_allocator(
    engines0: i64,
    cars0: i64,
    steps: i64,
    rail_cap: i64,
    shift_add: i64,
    min_eng: i64,
    spill_lim: i64,
    wait_wt: i64,
    bonus: i64,
) -> i64 {
    let mut eng = engines0;
    let mut crs = cars0;
    let mut moved = 0i64;
    for i in 0..steps {
        let arr = (i * 13 + crs) % 21 + 11;
        eng = (eng + shift_add).min(rail_cap);
        crs += arr;
        if eng >= min_eng && !(crs < min_eng) {
            let haul = eng.min(crs.min(rail_cap / 3));
            eng -= haul;
            crs -= haul;
            moved += haul;
        } else if crs > spill_lim || eng == 0 {
            let divert = crs / 4 + 5;
            crs = (crs - divert).max(0);
        } else {
            let haul = eng.min(crs.min(shift_add / 2));
            eng -= haul;
            crs -= haul;
            moved += haul;
        }
    }
    if crs <= spill_lim && moved >= rail_cap {
        moved + eng * 2 + bonus
    } else if crs > spill_lim || moved == 0 {
        moved + (crs * wait_wt) / 10 + eng / 2
    } else {
        moved + eng / 3 + bonus / 2
    }
}

#[allow(clippy::too_many_arguments)]
pub fn eval_v5_plasma_coil_stabilizer(
    charge0: i64,
    plasma0: i64,
    steps: i64,
    min_chg: i64,
    pulse_cap: i64,
    inject: i64,
    cycle_mod: i64,
    ring_lim: i64,
) -> i64 {
    let mut ch = charge0;
    let mut pl = plasma0;
    let mut locked = 0i64;
    let mut streak = 0i64;
    for i in 0..steps {
        pl = (pl + inject + (i % 6) * 4).min(ring_lim * 3);
        let phase = (i + ch) % cycle_mod;
        if (phase == 0 || streak >= 2) && ch >= min_chg {
            let tx = pl.min(pulse_cap + streak * 6);
            pl -= tx;
            locked += tx;
            ch = (ch - min_chg / 2 - 5).max(0);
            streak += 1;
        } else if ch < min_chg && !(pl == 0) {
            ch = (ch + min_chg + 8).min(ring_lim);
            let drip = pl.min(pulse_cap / 4);
            pl -= drip;
            locked += drip;
            streak = 0;
        } else {
            ch = (ch + min_chg / 3 + 4).min(ring_lim);
            streak = 0;
        }
    }
    if ch >= min_chg && pl <= pulse_cap {
        locked * 2 + ch + streak * 8
    } else if locked >= ring_lim || streak >= 2 {
        locked + ch / 3 + pl / 4
    } else {
        locked + ch + pl / 5
    }
}

// ---------------------------------------------------------------------------
// Independent Reference Evaluators — Lockbox v6 (100% Disjoint From v1..v5)
// Wave E4b: 4 multi-stage stateful + clamp/min-max algebraic families with
// crisp 2/4-space nested bullet indentation verified 32/32 clean by prompt_lint.
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
pub fn eval_v6_tidal_turbine_governor(
    basin0: i64,
    surge0: i64,
    steps: i64,
    low_mark: i64,
    high_mark: i64,
    tide_base: i64,
    pen_rate: i64,
    gate_fee: i64,
    max_basin: i64,
) -> i64 {
    let mut lvl = basin0;
    let mut srg = surge0;
    let mut pen = 0i64;
    for i in 0..steps {
        let inflow = tide_base + (i % 4) * 9;
        if lvl >= high_mark && inflow >= srg {
            let excess = inflow - srg;
            lvl = (lvl + excess / 3).min(max_basin);
            pen = (pen - excess / 4).max(0);
        } else if lvl < low_mark || srg > inflow + lvl {
            let short_gap = (srg - inflow).max(0);
            pen += (short_gap * pen_rate) / 8 + gate_fee;
            lvl = (lvl + low_mark / 2 + 6).min(max_basin);
        } else if inflow >= srg {
            lvl = (lvl + inflow - srg).min(max_basin);
            pen = (pen - (inflow - srg) / 6).max(0);
        } else {
            let draw = lvl.min(srg - inflow);
            lvl -= draw;
            pen += ((srg - inflow - draw) * pen_rate) / 8;
        }
        srg = (srg + (lvl % 11) - 4).max(12);
    }
    if lvl >= low_mark && pen <= gate_fee * 2 {
        lvl * 2 + gate_fee * 3 - lvl.min(pen / 2)
    } else if lvl < low_mark && pen > gate_fee * 2 {
        lvl + pen / 3 + low_mark
    } else {
        lvl + max_basin / 4 + pen / 5
    }
}

#[allow(clippy::too_many_arguments)]
pub fn eval_v6_bioreactor_feed_controller(
    culture0: i64,
    uptake0: i64,
    steps: i64,
    min_bio: i64,
    peak_bio: i64,
    feed_base: i64,
    fee_wt: i64,
    trip_pen: i64,
    vat_cap: i64,
) -> i64 {
    let mut bio = culture0;
    let mut up = uptake0;
    let mut fee = 0i64;
    for i in 0..steps {
        let dose = feed_base + (i % 5) * 7;
        if bio >= peak_bio && dose >= up {
            let extra = dose - up;
            bio = (bio + extra / 4).min(vat_cap);
            fee = (fee - extra / 5).max(0);
        } else if bio < min_bio || up > dose + bio {
            let miss = (up - dose).max(0);
            fee += (miss * fee_wt) / 7 + trip_pen;
            bio = (bio + min_bio / 3 + 5).min(vat_cap);
        } else if dose >= up {
            bio = (bio + dose - up).min(vat_cap);
            fee = (fee - (dose - up) / 5).max(0);
        } else {
            let use_b = bio.min(up - dose);
            bio -= use_b;
            fee += ((up - dose - use_b) * fee_wt) / 7;
        }
        up = (up + (bio % 9) - 3).max(15);
    }
    if bio >= min_bio && fee <= trip_pen * 3 {
        bio * 2 + trip_pen * 2 - bio.min(fee / 2)
    } else if bio < min_bio && fee > trip_pen * 3 {
        bio + fee / 4 + min_bio
    } else {
        bio + vat_cap / 5 + fee / 3
    }
}

#[allow(clippy::too_many_arguments)]
pub fn eval_v6_port_crane_berth_scheduler(
    cranes0: i64,
    cargo0: i64,
    steps: i64,
    berth_cap: i64,
    shift_inc: i64,
    min_crn: i64,
    quay_lim: i64,
    hold_wt: i64,
    reward: i64,
) -> i64 {
    let mut crn = cranes0;
    let mut crg = cargo0;
    let mut lifted = 0i64;
    for i in 0..steps {
        let ship = (i * 11 + crg) % 19 + 13;
        crn = (crn + shift_inc).min(berth_cap);
        crg += ship;
        if crn >= min_crn && !(crg < min_crn) {
            let move_n = crn.min(crg.min(berth_cap / 3));
            crn -= move_n;
            crg -= move_n;
            lifted += move_n;
        } else if crg > quay_lim || crn == 0 {
            let reroute = crg / 5 + 6;
            crg = (crg - reroute).max(0);
        } else {
            let move_n = crn.min(crg.min(shift_inc / 2));
            crn -= move_n;
            crg -= move_n;
            lifted += move_n;
        }
    }
    if crg <= quay_lim && lifted >= berth_cap {
        lifted + crn * 2 + reward
    } else if crg > quay_lim || lifted == 0 {
        lifted + (crg * hold_wt) / 10 + crn / 2
    } else {
        lifted + crn / 4 + reward / 2
    }
}

#[allow(clippy::too_many_arguments)]
pub fn eval_v6_quantum_cryocooler_balancer(
    cool0: i64,
    heat0: i64,
    steps: i64,
    min_cool: i64,
    vent_cap: i64,
    load_add: i64,
    sync_mod: i64,
    bank_lim: i64,
) -> i64 {
    let mut cl = cool0;
    let mut ht = heat0;
    let mut vented = 0i64;
    let mut run_cnt = 0i64;
    for i in 0..steps {
        ht = (ht + load_add + (i % 5) * 6).min(bank_lim * 3);
        let slot = (i + cl) % sync_mod;
        if (slot == 0 || run_cnt >= 2) && cl >= min_cool {
            let dump = ht.min(vent_cap + run_cnt * 5);
            ht -= dump;
            vented += dump;
            cl = (cl - min_cool / 2 - 4).max(0);
            run_cnt += 1;
        } else if cl < min_cool && !(ht == 0) {
            cl = (cl + min_cool + 7).min(bank_lim);
            let bleed = ht.min(vent_cap / 4);
            ht -= bleed;
            vented += bleed;
            run_cnt = 0;
        } else {
            cl = (cl + min_cool / 3 + 5).min(bank_lim);
            run_cnt = 0;
        }
    }
    if cl >= min_cool && ht <= vent_cap {
        vented * 2 + cl + run_cnt * 7
    } else if vented >= bank_lim || run_cnt >= 2 {
        vented + cl / 3 + ht / 4
    } else {
        vented + cl + ht / 5
    }
}

// ---------------------------------------------------------------------------
// Independent Reference Evaluators — Lockbox v7 (100% Disjoint From v1..v6)
// Wave E5: 4 genuinely harder adversarial 4-register coupled stateful families
// with subtle tie-breaks, clamp-order, parity-gated feedback, and multi-stage
// accumulator interactions (100% unambiguous & prompt_lint clean!).
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
pub fn eval_v7_maglev_flux_damper(
    coil0: i64,
    drift0: i64,
    steps: i64,
    min_coil: i64,
    hi_drift: i64,
    pulse_in: i64,
    damp_lim: i64,
    sway_mod: i64,
    rail_cap: i64,
) -> i64 {
    let mut coil = coil0;
    let mut drift = drift0;
    let mut damped = 0i64;
    let mut streak = 0i64;
    for i in 0..steps {
        let surge = pulse_in + ((i * 3 + streak) % sway_mod) * 5;
        drift = (drift + surge).min(rail_cap * 3);
        let parity = (i + coil + streak) % 2;
        if (drift >= hi_drift || streak >= 2) && coil >= min_coil {
            let cut = if parity == 0 && !(drift < hi_drift) {
                let c = drift.min(damp_lim + streak * 7);
                coil = (coil - damp_lim / 2 - 4).max(0);
                streak += 2;
                c
            } else {
                let c = drift.min(damp_lim + streak * 3);
                coil = (coil - min_coil / 3 - 2).max(0);
                streak += 1;
                c
            };
            drift -= cut;
            damped += cut;
        } else if coil < min_coil && (drift > hi_drift / 2 || parity == 1) {
            coil = (coil + min_coil + (drift % 7) + 5).min(rail_cap);
            let bleed = drift.min(damp_lim / 4);
            drift -= bleed;
            damped += bleed;
            streak = (streak - 1).max(0);
        } else {
            coil = (coil + min_coil / 3 + 4).min(rail_cap);
            streak = 0;
        }
        if parity == 1 && drift > coil {
            let trim = drift.min(coil / 5 + 3);
            drift = (drift - trim).max(0);
        }
    }
    if coil >= min_coil && drift <= damp_lim && streak >= 2 {
        damped * 2 + coil + streak * 9
    } else if damped >= rail_cap && !(drift > hi_drift) {
        damped + coil / 2 + streak * 6
    } else if drift > hi_drift || coil < min_coil {
        (damped - drift / 3).max(0) + coil / 4
    } else {
        damped + coil + drift / 5
    }
}

#[allow(clippy::too_many_arguments)]
pub fn eval_v7_optical_ring_scheduler(
    buf0: i64,
    cred0: i64,
    steps: i64,
    lo_cred: i64,
    hi_buf: i64,
    arr_base: i64,
    rate_lim: i64,
    tie_bias: i64,
    cap_lim: i64,
) -> i64 {
    let mut buf = buf0;
    let mut cred = cred0;
    let mut routed = 0i64;
    let mut pen = 0i64;
    for i in 0..steps {
        let arr = arr_base + ((i * 7 + buf) % 19) + (cred % 5) * 3;
        buf = (buf + arr).min(cap_lim * 2);
        cred = (cred + lo_cred / 2 + (i % 3) * 6).min(cap_lim);
        if cred >= lo_cred && buf >= hi_buf {
            let tx = if cred >= buf {
                let t = buf.min(rate_lim + tie_bias);
                pen = (pen - t / 5).max(0);
                t
            } else {
                let t = cred.min(buf.min(rate_lim));
                pen += (buf - t) / 6;
                t
            };
            buf -= tx;
            let spend = cred.min(tx / 2 + 4);
            cred -= spend;
            routed += tx;
        } else if buf > hi_buf || (cred < lo_cred && !(buf == 0)) {
            let drop_n = buf / 4 + 5;
            buf = (buf - drop_n).max(0);
            pen += drop_n / 2 + tie_bias;
            cred = (cred + lo_cred / 3 + 3).min(cap_lim);
        } else {
            let tx = cred.min(buf.min(rate_lim / 2));
            buf -= tx;
            cred -= tx;
            routed += tx;
            pen = (pen - 3).max(0);
        }
        if pen > routed / 3 && (i % 2) == 0 {
            let boosted = (cred + tie_bias - 4).min(cap_lim);
            cred = boosted.max(lo_cred / 2);
        }
    }
    if buf <= hi_buf && pen <= tie_bias * 3 {
        routed * 2 + cred - routed.min(pen)
    } else if routed >= cap_lim && cred >= lo_cred {
        routed + cred + cap_lim / 4 - cred.min(pen / 2)
    } else if pen > tie_bias * 3 || buf > hi_buf {
        (routed - pen / 3).max(0) + buf / 4
    } else {
        routed + cred / 2 + pen / 5
    }
}

#[allow(clippy::too_many_arguments)]
pub fn eval_v7_cryo_isotope_cascade(
    stage_a0: i64,
    stage_b0: i64,
    steps: i64,
    split_th: i64,
    cap_ab: i64,
    feed_in: i64,
    fee_wt: i64,
    trip_pen: i64,
    mod_k: i64,
) -> i64 {
    let mut sa = stage_a0;
    let mut sb = stage_b0;
    let mut yield_tot = 0i64;
    let mut faults = 0i64;
    for i in 0..steps {
        let inflow = feed_in + ((i * 5 + faults) % mod_k) * 7;
        sa = (sa + inflow).min(cap_ab);
        if sa >= split_th && sb >= split_th {
            let xfer = (sa - split_th / 2).min(sb / 2 + 8);
            sa = (sa - xfer).max(0);
            sb = (sb + xfer / 2).min(cap_ab);
            yield_tot += xfer;
            faults = (faults - 1).max(0);
        } else if sa < split_th || sb > cap_ab - split_th / 2 {
            if (sa + sb) % 2 == 0 {
                let shift = sb.min(split_th / 2);
                sb -= shift;
                sa = (sa + shift + 6).min(cap_ab);
                faults += 1;
            } else {
                sa = (sa + split_th / 3 + 9).min(cap_ab);
                sb = (sb - split_th / 4).max(0);
                faults += 2;
            }
        } else {
            let xfer = sa.min(split_th / 2);
            sa -= xfer;
            sb = (sb + xfer).min(cap_ab);
            yield_tot += xfer / 2;
        }
        if sb > sa && faults >= 2 {
            let rebal = (sb - sa) / 3;
            sb -= rebal;
            sa = (sa + rebal).min(cap_ab);
        }
    }
    if faults <= 2 && yield_tot >= cap_ab {
        yield_tot * 2 + sa + sb - sa.min(faults * trip_pen)
    } else if sa >= split_th && !(sb < split_th) {
        yield_tot + (sa * fee_wt) / 10 + sb / 2
    } else if faults >= 4 || yield_tot == 0 {
        (yield_tot - (faults * trip_pen) / 2).max(0) + sa / 3 + sb / 3
    } else {
        yield_tot + sa / 2 + sb / 4 + trip_pen
    }
}

#[allow(clippy::too_many_arguments)]
pub fn eval_v7_orbital_swarm_ledger(
    fuel0: i64,
    load0: i64,
    steps: i64,
    lo_fuel: i64,
    hi_load: i64,
    harvest: i64,
    tx_cap: i64,
    fee_rate: i64,
    ring_max: i64,
) -> i64 {
    let mut fuel = fuel0;
    let mut load = load0;
    let mut score = 0i64;
    let mut heat = 0i64;
    for i in 0..steps {
        let gain = harvest + ((i + heat) % 5) * 6;
        fuel = (fuel + gain).min(ring_max);
        load = (load + (i % 4) * 9 + 11).min(ring_max * 2);
        if fuel >= lo_fuel && load >= hi_load && !(heat >= lo_fuel) {
            let work = fuel.min(load.min(tx_cap + (i % 3) * 10));
            fuel -= work;
            load -= work;
            score += work;
            heat = (heat + work / 3 + 5).min(ring_max);
        } else if heat >= lo_fuel || fuel < lo_fuel {
            let cool = heat.min(lo_fuel / 2 + 7);
            heat -= cool;
            fuel = (fuel + lo_fuel / 3 + 8).min(ring_max);
            if load > hi_load && (i + heat) % 2 == 1 {
                let shed = load.min(tx_cap / 2);
                load -= shed;
                score += (shed * fee_rate) / 12;
            }
        } else {
            let work = fuel.min(load.min(tx_cap / 2));
            fuel -= work;
            load -= work;
            score += work;
            heat = (heat - 6).max(0);
        }
        if load >= fuel && heat > 0 {
            let pen_h = score.min((heat * fee_rate) / 20);
            score -= pen_h;
            heat = (heat - 4).max(0);
        }
    }
    if fuel >= lo_fuel && heat <= lo_fuel / 2 && load <= hi_load {
        score * 2 + fuel + (ring_max - heat) / 3
    } else if score >= ring_max && !(heat >= lo_fuel) {
        score + fuel / 2 + lo_fuel
    } else if heat >= lo_fuel || fuel < lo_fuel {
        (score - heat / 2).max(0) + fuel / 3 + load / 5
    } else {
        score + fuel / 2 + load / 4
    }
}

// ---------------------------------------------------------------------------
// Data Structures: Manifest, Sealed Contracts, Submissions, Graded Bundle
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ZeroChkSymManifest {
    pub lockbox_id: String,
    pub population_id: String,
    pub cohort_count: usize,
    pub episodes_per_cohort: usize,
    pub total_episodes: usize,
    pub public_checks_per_prompt: usize,
    pub seed: u64,
    pub public_tasks_sha256: String,
    pub sealed_contracts_sha256: String,
    pub cohort_digests: BTreeMap<String, String>,
    pub task_digests: BTreeMap<String, String>,
}

impl ZeroChkSymManifest {
    pub fn to_json(&self) -> JsonValue {
        let mut m = BTreeMap::new();
        m.insert(
            "schema_version".into(),
            JsonValue::String(ZERO_CHK_SYM_MANIFEST_SCHEMA.into()),
        );
        m.insert(
            "lockbox_id".into(),
            JsonValue::String(self.lockbox_id.clone()),
        );
        m.insert(
            "population_id".into(),
            JsonValue::String(self.population_id.clone()),
        );
        m.insert(
            "cohort_count".into(),
            JsonValue::Uint(self.cohort_count as u64),
        );
        m.insert(
            "episodes_per_cohort".into(),
            JsonValue::Uint(self.episodes_per_cohort as u64),
        );
        m.insert(
            "total_episodes".into(),
            JsonValue::Uint(self.total_episodes as u64),
        );
        m.insert(
            "public_checks_per_prompt".into(),
            JsonValue::Uint(self.public_checks_per_prompt as u64),
        );
        m.insert("seed".into(), JsonValue::Uint(self.seed));
        m.insert(
            "public_tasks_sha256".into(),
            JsonValue::String(self.public_tasks_sha256.clone()),
        );
        m.insert(
            "sealed_contracts_sha256".into(),
            JsonValue::String(self.sealed_contracts_sha256.clone()),
        );
        let cohort_obj: BTreeMap<String, JsonValue> = self
            .cohort_digests
            .iter()
            .map(|(k, v)| (k.clone(), JsonValue::String(v.clone())))
            .collect();
        m.insert("cohort_digests".into(), JsonValue::Object(cohort_obj));
        let task_obj: BTreeMap<String, JsonValue> = self
            .task_digests
            .iter()
            .map(|(k, v)| (k.clone(), JsonValue::String(v.clone())))
            .collect();
        m.insert("task_digests".into(), JsonValue::Object(task_obj));
        JsonValue::Object(m)
    }

    pub fn from_bytes(raw: &[u8], limits: ParseLimits) -> Result<Self, String> {
        let val = parse_bounded_bytes(raw, limits).map_err(|e| e.to_string())?;
        let schema = req_str(&val, "schema_version")?;
        if schema != ZERO_CHK_SYM_MANIFEST_SCHEMA {
            return Err(format!("unsupported manifest schema `{schema}`"));
        }
        let cohort_obj = val
            .req_field("cohort_digests")?
            .as_object()
            .ok_or("manifest `cohort_digests` must be object")?;
        let mut cohort_digests = BTreeMap::new();
        for (k, v) in cohort_obj {
            cohort_digests.insert(
                k.clone(),
                v.as_str()
                    .ok_or("cohort_digests value must be string")?
                    .to_string(),
            );
        }
        let task_obj = val
            .req_field("task_digests")?
            .as_object()
            .ok_or("manifest `task_digests` must be object")?;
        let mut task_digests = BTreeMap::new();
        for (k, v) in task_obj {
            task_digests.insert(
                k.clone(),
                v.as_str()
                    .ok_or("task_digests value must be string")?
                    .to_string(),
            );
        }
        Ok(Self {
            lockbox_id: req_str(&val, "lockbox_id")?,
            population_id: req_str(&val, "population_id")?,
            cohort_count: req_usize(&val, "cohort_count")?,
            episodes_per_cohort: req_usize(&val, "episodes_per_cohort")?,
            total_episodes: req_usize(&val, "total_episodes")?,
            public_checks_per_prompt: req_usize(&val, "public_checks_per_prompt")?,
            seed: req_u64(&val, "seed")?,
            public_tasks_sha256: req_str(&val, "public_tasks_sha256")?,
            sealed_contracts_sha256: req_str(&val, "sealed_contracts_sha256")?,
            cohort_digests,
            task_digests,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SealedZeroChkSymContract {
    pub task_id: String,
    pub cohort_index: usize,
    pub episode_index: usize,
    pub family: String,
    pub expected_answer: i64,
}

#[derive(Clone, Debug)]
pub struct GeneratedZeroChkSymLockbox {
    pub manifest: ZeroChkSymManifest,
    pub public_tasks_json: JsonValue,
    pub sealed_contracts_json: JsonValue,
    pub initial_ledger: LockboxLedger,
}

// ---------------------------------------------------------------------------
// Task Generators (4 Brand-New Zero-Check Stateful + Compound-Boolean Families)
// ---------------------------------------------------------------------------

struct GeneratedTaskSpec {
    family: &'static str,
    prompt: String,
    expected_answer: i64,
}

fn gen_family_task(rng: &mut Rng64, family_slot: usize) -> GeneratedTaskSpec {
    match family_slot % 4 {
        0 => {
            let temp0 = rng.range_i64(120, 480);
            let coolant0 = rng.range_i64(90, 360);
            let steps = rng.range_i64(8, 13);
            let hi_temp = rng.range_i64(260, 520);
            let lo_cool = rng.range_i64(70, 180);
            let boost = rng.range_i64(40, 130);
            let drain = rng.range_i64(30, 95);
            let cap = rng.range_i64(620, 1_050);
            let expected = eval_thermal_reactor_governor(
                temp0, coolant0, steps, hi_temp, lo_cool, boost, drain, cap,
            );
            let prompt = format!(
                "Compute the final integer thermal reactor governor score using exact integer division.\n\
                 Given integer inputs: temp0, coolant0, steps, hi_temp, lo_cool, boost, drain, cap.\n\
                 Rule:\n\
                 Start with t = temp0 and c = coolant0.\n\
                 Repeat for i = 0, 1, ..., steps - 1:\n\
                 - If t >= hi_temp and c >= lo_cool:\n\
                   - cool = min(c, lo_cool + (t - hi_temp) / 3)\n\
                   - t = max(0, t - cool - drain)\n\
                   - c = c - cool\n\
                 - Else if t >= hi_temp or c < lo_cool:\n\
                   - t = min(cap, t + boost / 2)\n\
                   - c = min(cap, c + lo_cool + (i % 4) * 5)\n\
                 - Else:\n\
                   - t = min(cap, t + boost + (c % 9))\n\
                   - c = max(0, c - drain / 2)\n\
                 After all steps finish:\n\
                 - If t < hi_temp and c >= lo_cool: return t + c * 2.\n\
                 - Else if t >= hi_temp and c < lo_cool: return max(0, t - c).\n\
                 - Else: return t + c.\n\
                 Target query: temp0 = {temp0}, coolant0 = {coolant0}, steps = {steps}, hi_temp = {hi_temp}, lo_cool = {lo_cool}, boost = {boost}, drain = {drain}, cap = {cap}.\n\
                 Return the exact integer answer for the target query."
            );
            GeneratedTaskSpec {
                family: FAMILY_THERMAL_REACTOR,
                prompt,
                expected_answer: expected,
            }
        }
        1 => {
            let charge0 = rng.range_i64(140, 420);
            let load0 = rng.range_i64(110, 320);
            let steps = rng.range_i64(7, 12);
            let low_soc = rng.range_i64(80, 190);
            let high_soc = low_soc + rng.range_i64(160, 340);
            let solar = rng.range_i64(90, 280);
            let tariff = rng.range_i64(12, 35);
            let penalty = rng.range_i64(25, 85);
            let max_cap = high_soc + rng.range_i64(160, 420);
            let expected = eval_grid_battery_dispatch(
                charge0, load0, steps, low_soc, high_soc, solar, tariff, penalty, max_cap,
            );
            let prompt = format!(
                "Compute the final integer microgrid battery dispatch score using exact integer division.\n\
                 Given integer inputs: charge0, load0, steps, low_soc, high_soc, solar, tariff, penalty, max_cap.\n\
                 Rule:\n\
                 Start with soc = charge0, ld = load0, and cost = 0.\n\
                 Repeat for i = 0, 1, ..., steps - 1:\n\
                 - gen = solar + (i % 3) * 15\n\
                 - If soc >= high_soc and gen >= ld:\n\
                   - surplus = gen - ld\n\
                   - soc = min(max_cap, soc + surplus / 4)\n\
                   - cost = max(0, cost - surplus / 2)\n\
                 - Else if soc < low_soc or ld > gen + soc:\n\
                   - need = max(0, ld - gen)\n\
                   - cost = cost + (need * tariff) / 10 + penalty\n\
                   - soc = min(max_cap, soc + low_soc / 2)\n\
                 - Else:\n\
                   - If gen >= ld:\n\
                     - soc = min(max_cap, soc + gen - ld)\n\
                   - Else:\n\
                     - draw = min(soc, ld - gen)\n\
                     - soc = soc - draw\n\
                     - cost = cost + ((ld - gen - draw) * tariff) / 10\n\
                 - ld = max(10, ld + (soc % 13) - 6)\n\
                 After all steps finish:\n\
                 - If soc >= low_soc and cost <= penalty * 3: return soc * 2 + penalty * 2 - cost / 2.\n\
                 - Else: return soc + max_cap / 4 + cost / 3.\n\
                 Target query: charge0 = {charge0}, load0 = {load0}, steps = {steps}, low_soc = {low_soc}, high_soc = {high_soc}, solar = {solar}, tariff = {tariff}, penalty = {penalty}, max_cap = {max_cap}.\n\
                 Return the exact integer answer for the target query."
            );
            GeneratedTaskSpec {
                family: FAMILY_GRID_BATTERY,
                prompt,
                expected_answer: expected,
            }
        }
        2 => {
            let tokens0 = rng.range_i64(60, 260);
            let backlog0 = rng.range_i64(90, 380);
            let steps = rng.range_i64(8, 13);
            let burst_cap = rng.range_i64(220, 520);
            let refill = rng.range_i64(35, 115);
            let min_tok = rng.range_i64(45, 140);
            let drop_lim = rng.range_i64(240, 540);
            let weight_q = rng.range_i64(6, 18);
            let bonus = rng.range_i64(40, 150);
            let expected = eval_packet_token_shaper(
                tokens0, backlog0, steps, burst_cap, refill, min_tok, drop_lim, weight_q, bonus,
            );
            let prompt = format!(
                "Compute the final integer packet token-shaper score using exact integer division.\n\
                 Given integer inputs: tokens0, backlog0, steps, burst_cap, refill, min_tok, drop_lim, weight_q, bonus.\n\
                 Rule:\n\
                 Start with tok = tokens0, q = backlog0, and sent = 0.\n\
                 Repeat for i = 0, 1, ..., steps - 1:\n\
                 - arr = (i * 7 + q) % 25 + 10\n\
                 - tok = min(burst_cap, tok + refill)\n\
                 - q = q + arr\n\
                 - If tok >= min_tok and not (q < min_tok):\n\
                   - tx = min(tok, min(q, burst_cap / 2))\n\
                   - tok = tok - tx\n\
                   - q = q - tx\n\
                   - sent = sent + tx\n\
                 - Else if q > drop_lim or tok == 0:\n\
                   - drop_amt = q / 4 + 5\n\
                   - q = max(0, q - drop_amt)\n\
                 - Else:\n\
                   - tx = min(tok, min(q, refill / 2))\n\
                   - tok = tok - tx\n\
                   - q = q - tx\n\
                   - sent = sent + tx\n\
                 After all steps finish:\n\
                 - If q <= drop_lim and sent >= burst_cap: return sent + tok + bonus.\n\
                 - Else if q > drop_lim or sent == 0: return sent + (q * weight_q) / 10 + tok / 3.\n\
                 - Else: return sent + tok / 2.\n\
                 Target query: tokens0 = {tokens0}, backlog0 = {backlog0}, steps = {steps}, burst_cap = {burst_cap}, refill = {refill}, min_tok = {min_tok}, drop_lim = {drop_lim}, weight_q = {weight_q}, bonus = {bonus}.\n\
                 Return the exact integer answer for the target query."
            );
            GeneratedTaskSpec {
                family: FAMILY_PACKET_SHAPER,
                prompt,
                expected_answer: expected,
            }
        }
        _ => {
            let fuel0 = rng.range_i64(70, 260);
            let data0 = rng.range_i64(120, 440);
            let steps = rng.range_i64(8, 13);
            let min_fuel = rng.range_i64(55, 150);
            let tx_rate = rng.range_i64(60, 170);
            let harvest = rng.range_i64(35, 110);
            let link_mod = rng.range_i64(3, 7);
            let shield_cap = rng.range_i64(280, 640);
            let expected = eval_orbital_relay_window(
                fuel0, data0, steps, min_fuel, tx_rate, harvest, link_mod, shield_cap,
            );
            let prompt = format!(
                "Compute the final integer orbital relay telemetry score using exact integer division.\n\
                 Given integer inputs: fuel0, data0, steps, min_fuel, tx_rate, harvest, link_mod, shield_cap.\n\
                 Rule:\n\
                 Start with fuel = fuel0, buf = data0, downlinked = 0, and streak = 0.\n\
                 Repeat for i = 0, 1, ..., steps - 1:\n\
                 - buf = min(shield_cap * 3, buf + harvest + (i % 5) * 4)\n\
                 - window_open = (i + fuel) % link_mod\n\
                 - If (window_open == 0 or streak >= 2) and fuel >= min_fuel:\n\
                   - tx = min(buf, tx_rate + streak * 6)\n\
                   - buf = buf - tx\n\
                   - downlinked = downlinked + tx\n\
                   - fuel = max(0, fuel - min_fuel / 2 - 4)\n\
                   - streak = streak + 1\n\
                 - Else if fuel < min_fuel and not (buf == 0):\n\
                   - fuel = min(shield_cap, fuel + min_fuel + 8)\n\
                   - trickle = min(buf, tx_rate / 4)\n\
                   - buf = buf - trickle\n\
                   - downlinked = downlinked + trickle\n\
                   - streak = 0\n\
                 - Else:\n\
                   - fuel = min(shield_cap, fuel + min_fuel / 3 + 5)\n\
                   - streak = 0\n\
                 After all steps finish:\n\
                 - If fuel >= min_fuel and buf <= tx_rate: return downlinked * 2 + fuel.\n\
                 - Else if downlinked >= shield_cap or streak >= 2: return downlinked + fuel / 2 + buf / 5.\n\
                 - Else: return downlinked + fuel + buf / 4.\n\
                 Target query: fuel0 = {fuel0}, data0 = {data0}, steps = {steps}, min_fuel = {min_fuel}, tx_rate = {tx_rate}, harvest = {harvest}, link_mod = {link_mod}, shield_cap = {shield_cap}.\n\
                 Return the exact integer answer for the target query."
            );
            GeneratedTaskSpec {
                family: FAMILY_ORBITAL_RELAY,
                prompt,
                expected_answer: expected,
            }
        }
    }
}

fn gen_family_task_v2(rng: &mut Rng64, family_slot: usize) -> GeneratedTaskSpec {
    match family_slot % 4 {
        0 => {
            let press0 = rng.range_i64(130, 490);
            let flow0 = rng.range_i64(85, 340);
            let steps = rng.range_i64(8, 13);
            let hi_press = rng.range_i64(270, 540);
            let lo_flow = rng.range_i64(65, 175);
            let surge = rng.range_i64(45, 135);
            let vent = rng.range_i64(28, 92);
            let max_press = rng.range_i64(640, 1_080);
            let expected = eval_v2_cryo_pump_regulator(
                press0, flow0, steps, hi_press, lo_flow, surge, vent, max_press,
            );
            let prompt = format!(
                "Compute the final integer cryogenic pump regulator score using exact integer division.\n\
                 Given integer inputs: press0, flow0, steps, hi_press, lo_flow, surge, vent, max_press.\n\
                 Rule:\n\
                 Start with p = press0 and f = flow0.\n\
                 Repeat for i = 0, 1, ..., steps - 1:\n\
                 - If p >= hi_press and f >= lo_flow:\n\
                   - relief = min(f, lo_flow + (p - hi_press) / 4)\n\
                   - p = max(0, p - relief - vent)\n\
                   - f = f - relief\n\
                 - Else if p >= hi_press or f < lo_flow:\n\
                   - p = min(max_press, p + surge / 3)\n\
                   - f = min(max_press, f + lo_flow + (i % 5) * 4)\n\
                 - Else:\n\
                   - p = min(max_press, p + surge + (f % 11))\n\
                   - f = max(0, f - vent / 2)\n\
                 After all steps finish:\n\
                 - If p < hi_press and f >= lo_flow: return p * 2 + f.\n\
                 - Else if p >= hi_press and f < lo_flow: return max(0, p - f) + lo_flow.\n\
                 - Else: return p + f + (p % 7).\n\
                 Target query: press0 = {press0}, flow0 = {flow0}, steps = {steps}, hi_press = {hi_press}, lo_flow = {lo_flow}, surge = {surge}, vent = {vent}, max_press = {max_press}.\n\
                 Return the exact integer answer for the target query."
            );
            GeneratedTaskSpec {
                family: FAMILY_V2_CRYO_PUMP,
                prompt,
                expected_answer: expected,
            }
        }
        1 => {
            let vol0 = rng.range_i64(150, 440);
            let demand0 = rng.range_i64(120, 340);
            let steps = rng.range_i64(7, 12);
            let min_vol = rng.range_i64(85, 195);
            let flood_vol = min_vol + rng.range_i64(170, 350);
            let inflow = rng.range_i64(95, 290);
            let rate = rng.range_i64(10, 32);
            let fine = rng.range_i64(28, 90);
            let cap_vol = flood_vol + rng.range_i64(180, 440);
            let expected = eval_v2_hydro_reservoir_dispatch(
                vol0, demand0, steps, min_vol, flood_vol, inflow, rate, fine, cap_vol,
            );
            let prompt = format!(
                "Compute the final integer hydro reservoir dispatch score using exact integer division.\n\
                 Given integer inputs: vol0, demand0, steps, min_vol, flood_vol, inflow, rate, fine, cap_vol.\n\
                 Rule:\n\
                 Start with v = vol0, d = demand0, and fee = 0.\n\
                 Repeat for i = 0, 1, ..., steps - 1:\n\
                 - rain = inflow + (i % 4) * 12\n\
                 - If v >= flood_vol and rain >= d:\n\
                   - excess = rain - d\n\
                   - v = min(cap_vol, v + excess / 5)\n\
                   - fee = max(0, fee - excess / 3)\n\
                 - Else if v < min_vol or d > rain + v:\n\
                   - shortfall = max(0, d - rain)\n\
                   - fee = fee + (shortfall * rate) / 8 + fine\n\
                   - v = min(cap_vol, v + min_vol / 2)\n\
                 - Else:\n\
                   - If rain >= d:\n\
                     - v = min(cap_vol, v + rain - d)\n\
                   - Else:\n\
                     - release = min(v, d - rain)\n\
                     - v = v - release\n\
                     - fee = fee + ((d - rain - release) * rate) / 8\n\
                 - d = max(15, d + (v % 11) - 5)\n\
                 After all steps finish:\n\
                 - If v >= min_vol and fee <= fine * 2: return v * 2 + fine * 3 - min(v, fee / 2).\n\
                 - Else: return v + cap_vol / 5 + fee / 4.\n\
                 Target query: vol0 = {vol0}, demand0 = {demand0}, steps = {steps}, min_vol = {min_vol}, flood_vol = {flood_vol}, inflow = {inflow}, rate = {rate}, fine = {fine}, cap_vol = {cap_vol}.\n\
                 Return the exact integer answer for the target query."
            );
            GeneratedTaskSpec {
                family: FAMILY_V2_HYDRO_RESERVOIR,
                prompt,
                expected_answer: expected,
            }
        }
        2 => {
            let cranes0 = rng.range_i64(65, 270);
            let cars0 = rng.range_i64(95, 390);
            let steps = rng.range_i64(8, 13);
            let yard_cap = rng.range_i64(230, 540);
            let shift_add = rng.range_i64(40, 120);
            let min_cranes = rng.range_i64(50, 145);
            let spill_lim = rng.range_i64(250, 560);
            let hold_wt = rng.range_i64(7, 19);
            let reward = rng.range_i64(45, 160);
            let expected = eval_v2_freight_yard_scheduler(
                cranes0, cars0, steps, yard_cap, shift_add, min_cranes, spill_lim, hold_wt, reward,
            );
            let prompt = format!(
                "Compute the final integer freight yard scheduler score using exact integer division.\n\
                 Given integer inputs: cranes0, cars0, steps, yard_cap, shift_add, min_cranes, spill_lim, hold_wt, reward.\n\
                 Rule:\n\
                 Start with cr = cranes0, cars = cars0, and shipped = 0.\n\
                 Repeat for i = 0, 1, ..., steps - 1:\n\
                 - incoming = (i * 9 + cars) % 23 + 12\n\
                 - cr = min(yard_cap, cr + shift_add)\n\
                 - cars = cars + incoming\n\
                 - If cr >= min_cranes and not (cars < min_cranes):\n\
                   - moved = min(cr, min(cars, yard_cap / 3))\n\
                   - cr = cr - moved\n\
                   - cars = cars - moved\n\
                   - shipped = shipped + moved\n\
                 - Else if cars > spill_lim or cr == 0:\n\
                   - divert = cars / 5 + 6\n\
                   - cars = max(0, cars - divert)\n\
                 - Else:\n\
                   - moved = min(cr, min(cars, shift_add / 2))\n\
                   - cr = cr - moved\n\
                   - cars = cars - moved\n\
                   - shipped = shipped + moved\n\
                 After all steps finish:\n\
                 - If cars <= spill_lim and shipped >= yard_cap: return shipped + cr * 2 + reward.\n\
                 - Else if cars > spill_lim or shipped == 0: return shipped + (cars * hold_wt) / 12 + cr / 2.\n\
                 - Else: return shipped + cr / 3 + reward / 2.\n\
                 Target query: cranes0 = {cranes0}, cars0 = {cars0}, steps = {steps}, yard_cap = {yard_cap}, shift_add = {shift_add}, min_cranes = {min_cranes}, spill_lim = {spill_lim}, hold_wt = {hold_wt}, reward = {reward}.\n\
                 Return the exact integer answer for the target query."
            );
            GeneratedTaskSpec {
                family: FAMILY_V2_FREIGHT_YARD,
                prompt,
                expected_answer: expected,
            }
        }
        _ => {
            let cell0 = rng.range_i64(75, 270);
            let backlog0 = rng.range_i64(130, 450);
            let steps = rng.range_i64(8, 13);
            let min_cell = rng.range_i64(60, 155);
            let bw_rate = rng.range_i64(65, 175);
            let ingest = rng.range_i64(38, 115);
            let slot_mod = rng.range_i64(3, 8);
            let pack_cap = rng.range_i64(290, 660);
            let expected = eval_v2_mesh_beacon_allocator(
                cell0, backlog0, steps, min_cell, bw_rate, ingest, slot_mod, pack_cap,
            );
            let prompt = format!(
                "Compute the final integer mesh beacon allocator score using exact integer division.\n\
                 Given integer inputs: cell0, backlog0, steps, min_cell, bw_rate, ingest, slot_mod, pack_cap.\n\
                 Rule:\n\
                 Start with cell = cell0, pkt = backlog0, delivered = 0, and combo = 0.\n\
                 Repeat for i = 0, 1, ..., steps - 1:\n\
                 - pkt = min(pack_cap * 3, pkt + ingest + (i % 6) * 5)\n\
                 - phase = (i + cell) % slot_mod\n\
                 - If (phase == 0 or combo >= 2) and cell >= min_cell:\n\
                   - sent = min(pkt, bw_rate + combo * 8)\n\
                   - pkt = pkt - sent\n\
                   - delivered = delivered + sent\n\
                   - cell = max(0, cell - min_cell / 2 - 5)\n\
                   - combo = combo + 1\n\
                 - Else if cell < min_cell and not (pkt == 0):\n\
                   - cell = min(pack_cap, cell + min_cell + 9)\n\
                   - drip = min(pkt, bw_rate / 5)\n\
                   - pkt = pkt - drip\n\
                   - delivered = delivered + drip\n\
                   - combo = 0\n\
                 - Else:\n\
                   - cell = min(pack_cap, cell + min_cell / 4 + 6)\n\
                   - combo = 0\n\
                 After all steps finish:\n\
                 - If cell >= min_cell and pkt <= bw_rate: return delivered * 2 + cell + combo * 10.\n\
                 - Else if delivered >= pack_cap or combo >= 2: return delivered + cell / 3 + pkt / 4.\n\
                 - Else: return delivered + cell + pkt / 5.\n\
                 Target query: cell0 = {cell0}, backlog0 = {backlog0}, steps = {steps}, min_cell = {min_cell}, bw_rate = {bw_rate}, ingest = {ingest}, slot_mod = {slot_mod}, pack_cap = {pack_cap}.\n\
                 Return the exact integer answer for the target query."
            );
            GeneratedTaskSpec {
                family: FAMILY_V2_MESH_BEACON,
                prompt,
                expected_answer: expected,
            }
        }
    }
}

fn gen_family_task_v3(rng: &mut Rng64, family_slot: usize) -> GeneratedTaskSpec {
    match family_slot % 4 {
        0 => {
            let heat0 = rng.range_i64(145, 435);
            let draw0 = rng.range_i64(115, 335);
            let steps = rng.range_i64(7, 12);
            let low_heat = rng.range_i64(85, 195);
            let peak_heat = low_heat + rng.range_i64(165, 345);
            let intake = rng.range_i64(90, 285);
            let tariff = rng.range_i64(11, 34);
            let surcharge = rng.range_i64(26, 88);
            let max_heat = peak_heat + rng.range_i64(175, 435);
            let expected = eval_v3_thermal_storage_dispatch(
                heat0, draw0, steps, low_heat, peak_heat, intake, tariff, surcharge, max_heat,
            );
            let prompt = format!(
                "Compute the final integer thermal storage dispatch score using exact integer division.\n\
                 Given integer inputs: heat0, draw0, steps, low_heat, peak_heat, intake, tariff, surcharge, max_heat.\n\
                 Rule:\n\
                 Start with h = heat0, d = draw0, and tax = 0.\n\
                 Repeat for i = 0, 1, ..., steps - 1:\n\
                 - gain = intake + (i % 4) * 14\n\
                 - If h >= peak_heat and gain >= d:\n\
                   - extra = gain - d\n\
                   - h = min(max_heat, h + extra / 4)\n\
                   - tax = max(0, tax - extra / 3)\n\
                 - Else if h < low_heat or d > gain + h:\n\
                   - gap = max(0, d - gain)\n\
                   - tax = tax + (gap * tariff) / 9 + surcharge\n\
                   - h = min(max_heat, h + low_heat / 2)\n\
                 - Else:\n\
                   - If gain >= d:\n\
                     - h = min(max_heat, h + gain - d)\n\
                   - Else:\n\
                     - pull = min(h, d - gain)\n\
                     - h = h - pull\n\
                     - tax = tax + ((d - gain - pull) * tariff) / 9\n\
                 - d = max(18, d + (h % 13) - 6)\n\
                 After all steps finish:\n\
                 - If h >= low_heat and tax <= surcharge * 3: return h * 2 + surcharge * 2 - min(h, tax / 2).\n\
                 - Else: return h + max_heat / 4 + tax / 3.\n\
                 Target query: heat0 = {heat0}, draw0 = {draw0}, steps = {steps}, low_heat = {low_heat}, peak_heat = {peak_heat}, intake = {intake}, tariff = {tariff}, surcharge = {surcharge}, max_heat = {max_heat}.\n\
                 Return the exact integer answer for the target query."
            );
            GeneratedTaskSpec {
                family: FAMILY_V3_THERMAL_STORAGE,
                prompt,
                expected_answer: expected,
            }
        }
        1 => {
            let bus0 = rng.range_i64(155, 455);
            let demand0 = rng.range_i64(125, 345);
            let steps = rng.range_i64(7, 12);
            let floor_bus = rng.range_i64(90, 200);
            let rail_bus = floor_bus + rng.range_i64(175, 355);
            let array_gen = rng.range_i64(95, 295);
            let pen_rate = rng.range_i64(12, 36);
            let fault_fee = rng.range_i64(30, 92);
            let cap_bus = rail_bus + rng.range_i64(185, 445);
            let expected = eval_v3_orbital_power_bus_dispatch(
                bus0, demand0, steps, floor_bus, rail_bus, array_gen, pen_rate, fault_fee, cap_bus,
            );
            let prompt = format!(
                concat!(
                    "Compute the final integer orbital power bus dispatch score using exact integer division.\n",
                    "Given integer inputs: bus0, demand0, steps, floor_bus, rail_bus, array_gen, pen_rate, fault_fee, cap_bus.\n",
                    "Rule:\n",
                    "Start with b = bus0, w = demand0, and shed = 0.\n",
                    "Repeat for i = 0, 1, ..., steps - 1:\n",
                    "- pv = array_gen + (i % 5) * 10\n",
                    "- If b >= rail_bus and pv >= w:\n",
                    "  - spill = pv - w\n",
                    "  - b = min(cap_bus, b + spill / 5)\n",
                    "  - shed = max(0, shed - spill / 4)\n",
                    "- Else if b < floor_bus or w > pv + b:\n",
                    "  - deficit = max(0, w - pv)\n",
                    "  - shed = shed + (deficit * pen_rate) / 10 + fault_fee\n",
                    "  - b = min(cap_bus, b + floor_bus / 2 + 4)\n",
                    "- Else:\n",
                    "  - If pv >= w:\n",
                    "    - b = min(cap_bus, b + pv - w)\n",
                    "    - shed = max(0, shed - (pv - w) / 6)\n",
                    "  - Else:\n",
                    "    - assist = min(b, w - pv)\n",
                    "    - b = b - assist\n",
                    "    - shed = shed + ((w - pv - assist) * pen_rate) / 10\n",
                    "- w = max(20, w + (b % 9) - 4)\n",
                    "After all steps finish:\n",
                    "- If b >= floor_bus and shed <= fault_fee * 2: return b * 2 + fault_fee * 3 - min(b, shed / 2).\n",
                    "- Else if b < floor_bus and shed > fault_fee * 2: return b + shed / 2 + floor_bus.\n",
                    "- Else: return b + cap_bus / 5 + shed / 4.\n",
                    "Target query: bus0 = {bus0}, demand0 = {demand0}, steps = {steps}, floor_bus = {floor_bus}, rail_bus = {rail_bus}, array_gen = {array_gen}, pen_rate = {pen_rate}, fault_fee = {fault_fee}, cap_bus = {cap_bus}.\n",
                    "Return the exact integer answer for the target query."
                ),
                bus0 = bus0,
                demand0 = demand0,
                steps = steps,
                floor_bus = floor_bus,
                rail_bus = rail_bus,
                array_gen = array_gen,
                pen_rate = pen_rate,
                fault_fee = fault_fee,
                cap_bus = cap_bus,
            );
            GeneratedTaskSpec {
                family: FAMILY_V3_ORBITAL_POWER_BUS,
                prompt,
                expected_answer: expected,
            }
        }
        2 => {
            let valve0 = rng.range_i64(70, 280);
            let queue0 = rng.range_i64(100, 400);
            let steps = rng.range_i64(8, 13);
            let max_valve = rng.range_i64(240, 560);
            let topup = rng.range_i64(42, 125);
            let min_valve = rng.range_i64(52, 150);
            let alarm_q = rng.range_i64(260, 580);
            let pen_wt = rng.range_i64(8, 20);
            let credit = rng.range_i64(48, 165);
            let expected = eval_v3_subsea_valve_controller(
                valve0, queue0, steps, max_valve, topup, min_valve, alarm_q, pen_wt, credit,
            );
            let prompt = format!(
                "Compute the final integer subsea valve controller score using exact integer division.\n\
                 Given integer inputs: valve0, queue0, steps, max_valve, topup, min_valve, alarm_q, pen_wt, credit.\n\
                 Rule:\n\
                 Start with vl = valve0, q = queue0, and flushed = 0.\n\
                 Repeat for i = 0, 1, ..., steps - 1:\n\
                 - inflow = (i * 11 + q) % 27 + 14\n\
                 - vl = min(max_valve, vl + topup)\n\
                 - q = q + inflow\n\
                 - If vl >= min_valve and not (q < min_valve):\n\
                   - out = min(vl, min(q, max_valve / 3))\n\
                   - vl = vl - out\n\
                   - q = q - out\n\
                   - flushed = flushed + out\n\
                 - Else if q > alarm_q or vl == 0:\n\
                   - bleed = q / 4 + 7\n\
                   - q = max(0, q - bleed)\n\
                 - Else:\n\
                   - out = min(vl, min(q, topup / 2))\n\
                   - vl = vl - out\n\
                   - q = q - out\n\
                   - flushed = flushed + out\n\
                 After all steps finish:\n\
                 - If q <= alarm_q and flushed >= max_valve: return flushed + vl * 2 + credit.\n\
                 - Else if q > alarm_q or flushed == 0: return flushed + (q * pen_wt) / 10 + vl / 2.\n\
                 - Else: return flushed + vl / 3 + credit / 2.\n\
                 Target query: valve0 = {valve0}, queue0 = {queue0}, steps = {steps}, max_valve = {max_valve}, topup = {topup}, min_valve = {min_valve}, alarm_q = {alarm_q}, pen_wt = {pen_wt}, credit = {credit}.\n\
                 Return the exact integer answer for the target query."
            );
            GeneratedTaskSpec {
                family: FAMILY_V3_SUBSEA_VALVE,
                prompt,
                expected_answer: expected,
            }
        }
        _ => {
            let cap0 = rng.range_i64(80, 280);
            let jobs0 = rng.range_i64(135, 460);
            let steps = rng.range_i64(8, 13);
            let min_cap = rng.range_i64(62, 160);
            let line_rate = rng.range_i64(68, 180);
            let supply = rng.range_i64(40, 120);
            let cycle_mod = rng.range_i64(3, 8);
            let grid_max = rng.range_i64(300, 680);
            let expected = eval_v3_microgrid_feeder_router(
                cap0, jobs0, steps, min_cap, line_rate, supply, cycle_mod, grid_max,
            );
            let prompt = format!(
                "Compute the final integer microgrid feeder router score using exact integer division.\n\
                 Given integer inputs: cap0, jobs0, steps, min_cap, line_rate, supply, cycle_mod, grid_max.\n\
                 Rule:\n\
                 Start with cap = cap0, jobs = jobs0, routed = 0, and run = 0.\n\
                 Repeat for i = 0, 1, ..., steps - 1:\n\
                 - jobs = min(grid_max * 3, jobs + supply + (i % 5) * 6)\n\
                 - slot = (i + cap) % cycle_mod\n\
                 - If (slot == 0 or run >= 2) and cap >= min_cap:\n\
                   - tx = min(jobs, line_rate + run * 7)\n\
                   - jobs = jobs - tx\n\
                   - routed = routed + tx\n\
                   - cap = max(0, cap - min_cap / 2 - 4)\n\
                   - run = run + 1\n\
                 - Else if cap < min_cap and not (jobs == 0):\n\
                   - cap = min(grid_max, cap + min_cap + 10)\n\
                   - trickle = min(jobs, line_rate / 4)\n\
                   - jobs = jobs - trickle\n\
                   - routed = routed + trickle\n\
                   - run = 0\n\
                 - Else:\n\
                   - cap = min(grid_max, cap + min_cap / 3 + 5)\n\
                   - run = 0\n\
                 After all steps finish:\n\
                 - If cap >= min_cap and jobs <= line_rate: return routed * 2 + cap + run * 8.\n\
                 - Else if routed >= grid_max or run >= 2: return routed + cap / 3 + jobs / 4.\n\
                 - Else: return routed + cap + jobs / 5.\n\
                 Target query: cap0 = {cap0}, jobs0 = {jobs0}, steps = {steps}, min_cap = {min_cap}, line_rate = {line_rate}, supply = {supply}, cycle_mod = {cycle_mod}, grid_max = {grid_max}.\n\
                 Return the exact integer answer for the target query."
            );
            GeneratedTaskSpec {
                family: FAMILY_V3_MICROGRID_FEEDER,
                prompt,
                expected_answer: expected,
            }
        }
    }
}

fn gen_family_task_v4(rng: &mut Rng64, family_slot: usize) -> GeneratedTaskSpec {
    match family_slot % 4 {
        0 => {
            let tank0 = rng.range_i64(150, 445);
            let draw0 = rng.range_i64(120, 340);
            let steps = rng.range_i64(7, 12);
            let low_mark = rng.range_i64(88, 196);
            let high_mark = low_mark + rng.range_i64(170, 350);
            let boil_in = rng.range_i64(92, 290);
            let rate_k = rng.range_i64(12, 35);
            let alarm_fee = rng.range_i64(28, 90);
            let tank_cap = high_mark + rng.range_i64(180, 440);
            let expected = eval_v4_lunar_cryo_bus_dispatch(
                tank0, draw0, steps, low_mark, high_mark, boil_in, rate_k, alarm_fee, tank_cap,
            );
            let prompt = format!(
                concat!(
                    "Compute the final integer lunar cryogenic bus dispatch score using exact integer division.\n",
                    "Given integer inputs: tank0, draw0, steps, low_mark, high_mark, boil_in, rate_k, alarm_fee, tank_cap.\n",
                    "Rule:\n",
                    "Start with tk = tank0, dr = draw0, and pen = 0.\n",
                    "Repeat for i = 0, 1, ..., steps - 1:\n",
                    "- boil = boil_in + (i % 4) * 12\n",
                    "- If tk >= high_mark and boil >= dr:\n",
                    "  - extra = boil - dr\n",
                    "  - tk = min(tank_cap, tk + extra / 4)\n",
                    "  - pen = max(0, pen - extra / 3)\n",
                    "- Else if tk < low_mark or dr > boil + tk:\n",
                    "  - gap = max(0, dr - boil)\n",
                    "  - pen = pen + (gap * rate_k) / 10 + alarm_fee\n",
                    "  - tk = min(tank_cap, tk + low_mark / 2 + 5)\n",
                    "- Else:\n",
                    "  - If boil >= dr:\n",
                    "    - tk = min(tank_cap, tk + boil - dr)\n",
                    "    - pen = max(0, pen - (boil - dr) / 5)\n",
                    "  - Else:\n",
                    "    - tap = min(tk, dr - boil)\n",
                    "    - tk = tk - tap\n",
                    "    - pen = pen + ((dr - boil - tap) * rate_k) / 10\n",
                    "- dr = max(16, dr + (tk % 11) - 5)\n",
                    "After all steps finish:\n",
                    "- If tk >= low_mark and pen <= alarm_fee * 2: return tk * 2 + alarm_fee * 3 - min(tk, pen / 2).\n",
                    "- Else if tk < low_mark and pen > alarm_fee * 2: return tk + pen / 2 + low_mark.\n",
                    "- Else: return tk + tank_cap / 5 + pen / 4.\n",
                    "Target query: tank0 = {tank0}, draw0 = {draw0}, steps = {steps}, low_mark = {low_mark}, high_mark = {high_mark}, boil_in = {boil_in}, rate_k = {rate_k}, alarm_fee = {alarm_fee}, tank_cap = {tank_cap}.\n",
                    "Return the exact integer answer for the target query."
                ),
                tank0 = tank0,
                draw0 = draw0,
                steps = steps,
                low_mark = low_mark,
                high_mark = high_mark,
                boil_in = boil_in,
                rate_k = rate_k,
                alarm_fee = alarm_fee,
                tank_cap = tank_cap,
            );
            GeneratedTaskSpec {
                family: FAMILY_V4_LUNAR_CRYO_BUS,
                prompt,
                expected_answer: expected,
            }
        }
        1 => {
            let steam0 = rng.range_i64(160, 460);
            let load0 = rng.range_i64(125, 345);
            let steps = rng.range_i64(7, 12);
            let min_psi = rng.range_i64(90, 200);
            let peak_psi = min_psi + rng.range_i64(175, 355);
            let vent_in = rng.range_i64(95, 295);
            let unit_cost = rng.range_i64(10, 32);
            let fault_pen = rng.range_i64(30, 92);
            let max_psi = peak_psi + rng.range_i64(185, 445);
            let expected = eval_v4_geothermal_steam_manifold(
                steam0, load0, steps, min_psi, peak_psi, vent_in, unit_cost, fault_pen, max_psi,
            );
            let prompt = format!(
                concat!(
                    "Compute the final integer geothermal steam manifold score using exact integer division.\n",
                    "Given integer inputs: steam0, load0, steps, min_psi, peak_psi, vent_in, unit_cost, fault_pen, max_psi.\n",
                    "Rule:\n",
                    "Start with st = steam0, ld = load0, and cost = 0.\n",
                    "Repeat for i = 0, 1, ..., steps - 1:\n",
                    "- inflow = vent_in + (i % 5) * 9\n",
                    "- If st >= peak_psi and inflow >= ld:\n",
                    "  - margin = inflow - ld\n",
                    "  - st = min(max_psi, st + margin / 5)\n",
                    "  - cost = max(0, cost - margin / 4)\n",
                    "- Else if st < min_psi or ld > inflow + st:\n",
                    "  - deficit = max(0, ld - inflow)\n",
                    "  - cost = cost + (deficit * unit_cost) / 8 + fault_pen\n",
                    "  - st = min(max_psi, st + min_psi / 3 + 6)\n",
                    "- Else:\n",
                    "  - If inflow >= ld:\n",
                    "    - st = min(max_psi, st + inflow - ld)\n",
                    "    - cost = max(0, cost - (inflow - ld) / 6)\n",
                    "  - Else:\n",
                    "    - draw = min(st, ld - inflow)\n",
                    "    - st = st - draw\n",
                    "    - cost = cost + ((ld - inflow - draw) * unit_cost) / 8\n",
                    "- ld = max(18, ld + (st % 13) - 6)\n",
                    "After all steps finish:\n",
                    "- If st >= min_psi and cost <= fault_pen * 3: return st * 2 + fault_pen * 2 - min(st, cost / 2).\n",
                    "- Else if st < min_psi and cost > fault_pen * 3: return st + cost / 3 + min_psi.\n",
                    "- Else: return st + max_psi / 4 + cost / 5.\n",
                    "Target query: steam0 = {steam0}, load0 = {load0}, steps = {steps}, min_psi = {min_psi}, peak_psi = {peak_psi}, vent_in = {vent_in}, unit_cost = {unit_cost}, fault_pen = {fault_pen}, max_psi = {max_psi}.\n",
                    "Return the exact integer answer for the target query."
                ),
                steam0 = steam0,
                load0 = load0,
                steps = steps,
                min_psi = min_psi,
                peak_psi = peak_psi,
                vent_in = vent_in,
                unit_cost = unit_cost,
                fault_pen = fault_pen,
                max_psi = max_psi,
            );
            GeneratedTaskSpec {
                family: FAMILY_V4_GEOTHERMAL_STEAM,
                prompt,
                expected_answer: expected,
            }
        }
        2 => {
            let quota0 = rng.range_i64(70, 275);
            let backlog0 = rng.range_i64(100, 395);
            let steps = rng.range_i64(8, 13);
            let band_cap = rng.range_i64(240, 560);
            let grant = rng.range_i64(42, 125);
            let min_quota = rng.range_i64(52, 148);
            let drop_ceil = rng.range_i64(260, 580);
            let lag_wt = rng.range_i64(8, 20);
            let bonus = rng.range_i64(48, 165);
            let expected = eval_v4_satellite_band_scheduler(
                quota0, backlog0, steps, band_cap, grant, min_quota, drop_ceil, lag_wt, bonus,
            );
            let prompt = format!(
                concat!(
                    "Compute the final integer satellite band scheduler score using exact integer division.\n",
                    "Given integer inputs: quota0, backlog0, steps, band_cap, grant, min_quota, drop_ceil, lag_wt, bonus.\n",
                    "Rule:\n",
                    "Start with qt = quota0, bg = backlog0, and sent = 0.\n",
                    "Repeat for i = 0, 1, ..., steps - 1:\n",
                    "- arr = (i * 11 + bg) % 23 + 12\n",
                    "- qt = min(band_cap, qt + grant)\n",
                    "- bg = bg + arr\n",
                    "- If qt >= min_quota and not (bg < min_quota):\n",
                    "  - tx = min(qt, min(bg, band_cap / 3))\n",
                    "  - qt = qt - tx\n",
                    "  - bg = bg - tx\n",
                    "  - sent = sent + tx\n",
                    "- Else if bg > drop_ceil or qt == 0:\n",
                    "  - shed = bg / 4 + 6\n",
                    "  - bg = max(0, bg - shed)\n",
                    "- Else:\n",
                    "  - tx = min(qt, min(bg, grant / 2))\n",
                    "  - qt = qt - tx\n",
                    "  - bg = bg - tx\n",
                    "  - sent = sent + tx\n",
                    "After all steps finish:\n",
                    "- If bg <= drop_ceil and sent >= band_cap: return sent + qt * 2 + bonus.\n",
                    "- Else if bg > drop_ceil or sent == 0: return sent + (bg * lag_wt) / 10 + qt / 2.\n",
                    "- Else: return sent + qt / 3 + bonus / 2.\n",
                    "Target query: quota0 = {quota0}, backlog0 = {backlog0}, steps = {steps}, band_cap = {band_cap}, grant = {grant}, min_quota = {min_quota}, drop_ceil = {drop_ceil}, lag_wt = {lag_wt}, bonus = {bonus}.\n",
                    "Return the exact integer answer for the target query."
                ),
                quota0 = quota0,
                backlog0 = backlog0,
                steps = steps,
                band_cap = band_cap,
                grant = grant,
                min_quota = min_quota,
                drop_ceil = drop_ceil,
                lag_wt = lag_wt,
                bonus = bonus,
            );
            GeneratedTaskSpec {
                family: FAMILY_V4_SATELLITE_BAND,
                prompt,
                expected_answer: expected,
            }
        }
        _ => {
            let flux0 = rng.range_i64(80, 280);
            let coil0 = rng.range_i64(135, 455);
            let steps = rng.range_i64(8, 13);
            let min_flux = rng.range_i64(62, 160);
            let pulse_lim = rng.range_i64(68, 180);
            let feed = rng.range_i64(40, 120);
            let cycle_mod = rng.range_i64(3, 8);
            let ring_cap = rng.range_i64(300, 680);
            let expected = eval_v4_fusion_magnet_balancer(
                flux0, coil0, steps, min_flux, pulse_lim, feed, cycle_mod, ring_cap,
            );
            let prompt = format!(
                concat!(
                    "Compute the final integer fusion magnet balancer score using exact integer division.\n",
                    "Given integer inputs: flux0, coil0, steps, min_flux, pulse_lim, feed, cycle_mod, ring_cap.\n",
                    "Rule:\n",
                    "Start with fl = flux0, cl = coil0, synced = 0, and streak = 0.\n",
                    "Repeat for i = 0, 1, ..., steps - 1:\n",
                    "- cl = min(ring_cap * 3, cl + feed + (i % 6) * 5)\n",
                    "- phase = (i + fl) % cycle_mod\n",
                    "- If (phase == 0 or streak >= 2) and fl >= min_flux:\n",
                    "  - tx = min(cl, pulse_lim + streak * 7)\n",
                    "  - cl = cl - tx\n",
                    "  - synced = synced + tx\n",
                    "  - fl = max(0, fl - min_flux / 2 - 4)\n",
                    "  - streak = streak + 1\n",
                    "- Else if fl < min_flux and not (cl == 0):\n",
                    "  - fl = min(ring_cap, fl + min_flux + 9)\n",
                    "  - drip = min(cl, pulse_lim / 4)\n",
                    "  - cl = cl - drip\n",
                    "  - synced = synced + drip\n",
                    "  - streak = 0\n",
                    "- Else:\n",
                    "  - fl = min(ring_cap, fl + min_flux / 3 + 5)\n",
                    "  - streak = 0\n",
                    "After all steps finish:\n",
                    "- If fl >= min_flux and cl <= pulse_lim: return synced * 2 + fl + streak * 9.\n",
                    "- Else if synced >= ring_cap or streak >= 2: return synced + fl / 3 + cl / 4.\n",
                    "- Else: return synced + fl + cl / 5.\n",
                    "Target query: flux0 = {flux0}, coil0 = {coil0}, steps = {steps}, min_flux = {min_flux}, pulse_lim = {pulse_lim}, feed = {feed}, cycle_mod = {cycle_mod}, ring_cap = {ring_cap}.\n",
                    "Return the exact integer answer for the target query."
                ),
                flux0 = flux0,
                coil0 = coil0,
                steps = steps,
                min_flux = min_flux,
                pulse_lim = pulse_lim,
                feed = feed,
                cycle_mod = cycle_mod,
                ring_cap = ring_cap,
            );
            GeneratedTaskSpec {
                family: FAMILY_V4_FUSION_MAGNET,
                prompt,
                expected_answer: expected,
            }
        }
    }
}

fn gen_family_task_v5(rng: &mut Rng64, family_slot: usize) -> GeneratedTaskSpec {
    match family_slot % 4 {
        0 => {
            let brine0 = rng.range_i64(155, 450);
            let demand0 = rng.range_i64(118, 338);
            let steps = rng.range_i64(7, 12);
            let low_res = rng.range_i64(86, 194);
            let peak_res = low_res + rng.range_i64(168, 348);
            let intake_base = rng.range_i64(90, 288);
            let rate_k = rng.range_i64(11, 34);
            let fault_fee = rng.range_i64(26, 88);
            let tank_max = peak_res + rng.range_i64(178, 438);
            let expected = eval_v5_deepsea_desalination_dispatch(
                brine0,
                demand0,
                steps,
                low_res,
                peak_res,
                intake_base,
                rate_k,
                fault_fee,
                tank_max,
            );
            let prompt = format!(
                concat!(
                    "Compute the final integer deepsea desalination dispatch score using exact integer division.\n",
                    "Given integer inputs: brine0, demand0, steps, low_res, peak_res, intake_base, rate_k, fault_fee, tank_max.\n",
                    "Rule:\n",
                    "Start with res = brine0, dm = demand0, and pen = 0.\n",
                    "Repeat for i = 0, 1, ..., steps - 1:\n",
                    "- feed = intake_base + (i % 4) * 11\n",
                    "- If res >= peak_res and feed >= dm:\n",
                    "  - surplus = feed - dm\n",
                    "  - res = min(tank_max, res + surplus / 4)\n",
                    "  - pen = max(0, pen - surplus / 3)\n",
                    "- Else if res < low_res or dm > feed + res:\n",
                    "  - gap = max(0, dm - feed)\n",
                    "  - pen = pen + (gap * rate_k) / 9 + fault_fee\n",
                    "  - res = min(tank_max, res + low_res / 2 + 4)\n",
                    "- Else:\n",
                    "  - If feed >= dm:\n",
                    "    - res = min(tank_max, res + feed - dm)\n",
                    "    - pen = max(0, pen - (feed - dm) / 5)\n",
                    "  - Else:\n",
                    "    - pull = min(res, dm - feed)\n",
                    "    - res = res - pull\n",
                    "    - pen = pen + ((dm - feed - pull) * rate_k) / 9\n",
                    "- dm = max(14, dm + (res % 12) - 5)\n",
                    "After all steps finish:\n",
                    "- If res >= low_res and pen <= fault_fee * 2: return res * 2 + fault_fee * 3 - min(res, pen / 2).\n",
                    "- Else if res < low_res and pen > fault_fee * 2: return res + pen / 2 + low_res.\n",
                    "- Else: return res + tank_max / 5 + pen / 4.\n",
                    "Target query: brine0 = {brine0}, demand0 = {demand0}, steps = {steps}, low_res = {low_res}, peak_res = {peak_res}, intake_base = {intake_base}, rate_k = {rate_k}, fault_fee = {fault_fee}, tank_max = {tank_max}.\n",
                    "Return the exact integer answer for the target query."
                ),
                brine0 = brine0,
                demand0 = demand0,
                steps = steps,
                low_res = low_res,
                peak_res = peak_res,
                intake_base = intake_base,
                rate_k = rate_k,
                fault_fee = fault_fee,
                tank_max = tank_max,
            );
            GeneratedTaskSpec {
                family: FAMILY_V5_DEEPSEA_DESAL,
                prompt,
                expected_answer: expected,
            }
        }
        1 => {
            let bank0 = rng.range_i64(158, 458);
            let load0 = rng.range_i64(122, 342);
            let steps = rng.range_i64(7, 12);
            let floor_b = rng.range_i64(88, 198);
            let rail_b = floor_b + rng.range_i64(172, 352);
            let flux_in = rng.range_i64(94, 294);
            let unit_pen = rng.range_i64(10, 32);
            let trip_fee = rng.range_i64(28, 90);
            let cap_b = rail_b + rng.range_i64(182, 442);
            let expected = eval_v5_solar_kiln_thermal_bank(
                bank0, load0, steps, floor_b, rail_b, flux_in, unit_pen, trip_fee, cap_b,
            );
            let prompt = format!(
                concat!(
                    "Compute the final integer solar kiln thermal bank score using exact integer division.\n",
                    "Given integer inputs: bank0, load0, steps, floor_b, rail_b, flux_in, unit_pen, trip_fee, cap_b.\n",
                    "Rule:\n",
                    "Start with bk = bank0, ld = load0, and cost = 0.\n",
                    "Repeat for i = 0, 1, ..., steps - 1:\n",
                    "- heat = flux_in + (i % 5) * 8\n",
                    "- If bk >= rail_b and heat >= ld:\n",
                    "  - margin = heat - ld\n",
                    "  - bk = min(cap_b, bk + margin / 5)\n",
                    "  - cost = max(0, cost - margin / 4)\n",
                    "- Else if bk < floor_b or ld > heat + bk:\n",
                    "  - deficit = max(0, ld - heat)\n",
                    "  - cost = cost + (deficit * unit_pen) / 8 + trip_fee\n",
                    "  - bk = min(cap_b, bk + floor_b / 3 + 7)\n",
                    "- Else:\n",
                    "  - If heat >= ld:\n",
                    "    - bk = min(cap_b, bk + heat - ld)\n",
                    "    - cost = max(0, cost - (heat - ld) / 6)\n",
                    "  - Else:\n",
                    "    - draw = min(bk, ld - heat)\n",
                    "    - bk = bk - draw\n",
                    "    - cost = cost + ((ld - heat - draw) * unit_pen) / 8\n",
                    "- ld = max(16, ld + (bk % 10) - 4)\n",
                    "After all steps finish:\n",
                    "- If bk >= floor_b and cost <= trip_fee * 3: return bk * 2 + trip_fee * 2 - min(bk, cost / 2).\n",
                    "- Else if bk < floor_b and cost > trip_fee * 3: return bk + cost / 3 + floor_b.\n",
                    "- Else: return bk + cap_b / 4 + cost / 5.\n",
                    "Target query: bank0 = {bank0}, load0 = {load0}, steps = {steps}, floor_b = {floor_b}, rail_b = {rail_b}, flux_in = {flux_in}, unit_pen = {unit_pen}, trip_fee = {trip_fee}, cap_b = {cap_b}.\n",
                    "Return the exact integer answer for the target query."
                ),
                bank0 = bank0,
                load0 = load0,
                steps = steps,
                floor_b = floor_b,
                rail_b = rail_b,
                flux_in = flux_in,
                unit_pen = unit_pen,
                trip_fee = trip_fee,
                cap_b = cap_b,
            );
            GeneratedTaskSpec {
                family: FAMILY_V5_SOLAR_KILN,
                prompt,
                expected_answer: expected,
            }
        }
        2 => {
            let engines0 = rng.range_i64(72, 278);
            let cars0 = rng.range_i64(98, 392);
            let steps = rng.range_i64(8, 13);
            let rail_cap = rng.range_i64(242, 562);
            let shift_add = rng.range_i64(44, 126);
            let min_eng = rng.range_i64(54, 150);
            let spill_lim = rng.range_i64(262, 582);
            let wait_wt = rng.range_i64(8, 20);
            let bonus = rng.range_i64(46, 162);
            let expected = eval_v5_rail_freight_allocator(
                engines0, cars0, steps, rail_cap, shift_add, min_eng, spill_lim, wait_wt, bonus,
            );
            let prompt = format!(
                concat!(
                    "Compute the final integer rail freight allocator score using exact integer division.\n",
                    "Given integer inputs: engines0, cars0, steps, rail_cap, shift_add, min_eng, spill_lim, wait_wt, bonus.\n",
                    "Rule:\n",
                    "Start with eng = engines0, crs = cars0, and moved = 0.\n",
                    "Repeat for i = 0, 1, ..., steps - 1:\n",
                    "- arr = (i * 13 + crs) % 21 + 11\n",
                    "- eng = min(rail_cap, eng + shift_add)\n",
                    "- crs = crs + arr\n",
                    "- If eng >= min_eng and not (crs < min_eng):\n",
                    "  - haul = min(eng, min(crs, rail_cap / 3))\n",
                    "  - eng = eng - haul\n",
                    "  - crs = crs - haul\n",
                    "  - moved = moved + haul\n",
                    "- Else if crs > spill_lim or eng == 0:\n",
                    "  - divert = crs / 4 + 5\n",
                    "  - crs = max(0, crs - divert)\n",
                    "- Else:\n",
                    "  - haul = min(eng, min(crs, shift_add / 2))\n",
                    "  - eng = eng - haul\n",
                    "  - crs = crs - haul\n",
                    "  - moved = moved + haul\n",
                    "After all steps finish:\n",
                    "- If crs <= spill_lim and moved >= rail_cap: return moved + eng * 2 + bonus.\n",
                    "- Else if crs > spill_lim or moved == 0: return moved + (crs * wait_wt) / 10 + eng / 2.\n",
                    "- Else: return moved + eng / 3 + bonus / 2.\n",
                    "Target query: engines0 = {engines0}, cars0 = {cars0}, steps = {steps}, rail_cap = {rail_cap}, shift_add = {shift_add}, min_eng = {min_eng}, spill_lim = {spill_lim}, wait_wt = {wait_wt}, bonus = {bonus}.\n",
                    "Return the exact integer answer for the target query."
                ),
                engines0 = engines0,
                cars0 = cars0,
                steps = steps,
                rail_cap = rail_cap,
                shift_add = shift_add,
                min_eng = min_eng,
                spill_lim = spill_lim,
                wait_wt = wait_wt,
                bonus = bonus,
            );
            GeneratedTaskSpec {
                family: FAMILY_V5_RAIL_FREIGHT,
                prompt,
                expected_answer: expected,
            }
        }
        _ => {
            let charge0 = rng.range_i64(82, 282);
            let plasma0 = rng.range_i64(132, 452);
            let steps = rng.range_i64(8, 13);
            let min_chg = rng.range_i64(64, 162);
            let pulse_cap = rng.range_i64(70, 182);
            let inject = rng.range_i64(42, 122);
            let cycle_mod = rng.range_i64(3, 8);
            let ring_lim = rng.range_i64(302, 682);
            let expected = eval_v5_plasma_coil_stabilizer(
                charge0, plasma0, steps, min_chg, pulse_cap, inject, cycle_mod, ring_lim,
            );
            let prompt = format!(
                concat!(
                    "Compute the final integer plasma coil stabilizer score using exact integer division.\n",
                    "Given integer inputs: charge0, plasma0, steps, min_chg, pulse_cap, inject, cycle_mod, ring_lim.\n",
                    "Rule:\n",
                    "Start with ch = charge0, pl = plasma0, locked = 0, and streak = 0.\n",
                    "Repeat for i = 0, 1, ..., steps - 1:\n",
                    "- pl = min(ring_lim * 3, pl + inject + (i % 6) * 4)\n",
                    "- phase = (i + ch) % cycle_mod\n",
                    "- If (phase == 0 or streak >= 2) and ch >= min_chg:\n",
                    "  - tx = min(pl, pulse_cap + streak * 6)\n",
                    "  - pl = pl - tx\n",
                    "  - locked = locked + tx\n",
                    "  - ch = max(0, ch - min_chg / 2 - 5)\n",
                    "  - streak = streak + 1\n",
                    "- Else if ch < min_chg and not (pl == 0):\n",
                    "  - ch = min(ring_lim, ch + min_chg + 8)\n",
                    "  - drip = min(pl, pulse_cap / 4)\n",
                    "  - pl = pl - drip\n",
                    "  - locked = locked + drip\n",
                    "  - streak = 0\n",
                    "- Else:\n",
                    "  - ch = min(ring_lim, ch + min_chg / 3 + 4)\n",
                    "  - streak = 0\n",
                    "After all steps finish:\n",
                    "- If ch >= min_chg and pl <= pulse_cap: return locked * 2 + ch + streak * 8.\n",
                    "- Else if locked >= ring_lim or streak >= 2: return locked + ch / 3 + pl / 4.\n",
                    "- Else: return locked + ch + pl / 5.\n",
                    "Target query: charge0 = {charge0}, plasma0 = {plasma0}, steps = {steps}, min_chg = {min_chg}, pulse_cap = {pulse_cap}, inject = {inject}, cycle_mod = {cycle_mod}, ring_lim = {ring_lim}.\n",
                    "Return the exact integer answer for the target query."
                ),
                charge0 = charge0,
                plasma0 = plasma0,
                steps = steps,
                min_chg = min_chg,
                pulse_cap = pulse_cap,
                inject = inject,
                cycle_mod = cycle_mod,
                ring_lim = ring_lim,
            );
            GeneratedTaskSpec {
                family: FAMILY_V5_PLASMA_COIL,
                prompt,
                expected_answer: expected,
            }
        }
    }
}

fn gen_family_task_v6(rng: &mut Rng64, family_slot: usize) -> GeneratedTaskSpec {
    match family_slot % 4 {
        0 => {
            let basin0 = rng.range_i64(160, 445);
            let surge0 = rng.range_i64(115, 330);
            let steps = rng.range_i64(7, 12);
            let low_mark = rng.range_i64(84, 190);
            let high_mark = low_mark + rng.range_i64(165, 340);
            let tide_base = rng.range_i64(92, 282);
            let pen_rate = rng.range_i64(10, 31);
            let gate_fee = rng.range_i64(24, 86);
            let max_basin = high_mark + rng.range_i64(175, 430);
            let expected = eval_v6_tidal_turbine_governor(
                basin0, surge0, steps, low_mark, high_mark, tide_base, pen_rate, gate_fee,
                max_basin,
            );
            let prompt = format!(
                concat!(
                    "Compute the final integer tidal turbine governor score using exact integer division.\n",
                    "Given integer inputs: basin0, surge0, steps, low_mark, high_mark, tide_base, pen_rate, gate_fee, max_basin.\n",
                    "Rule:\n",
                    "Start with lvl = basin0, srg = surge0, and pen = 0.\n",
                    "Repeat for i = 0, 1, ..., steps - 1:\n",
                    "- inflow = tide_base + (i % 4) * 9\n",
                    "- If lvl >= high_mark and inflow >= srg:\n",
                    "  - excess = inflow - srg\n",
                    "  - lvl = min(max_basin, lvl + excess / 3)\n",
                    "  - pen = max(0, pen - excess / 4)\n",
                    "- Else if lvl < low_mark or srg > inflow + lvl:\n",
                    "  - short_gap = max(0, srg - inflow)\n",
                    "  - pen = pen + (short_gap * pen_rate) / 8 + gate_fee\n",
                    "  - lvl = min(max_basin, lvl + low_mark / 2 + 6)\n",
                    "- Else:\n",
                    "  - If inflow >= srg:\n",
                    "    - lvl = min(max_basin, lvl + inflow - srg)\n",
                    "    - pen = max(0, pen - (inflow - srg) / 6)\n",
                    "  - Else:\n",
                    "    - draw = min(lvl, srg - inflow)\n",
                    "    - lvl = lvl - draw\n",
                    "    - pen = pen + ((srg - inflow - draw) * pen_rate) / 8\n",
                    "- srg = max(12, srg + (lvl % 11) - 4)\n",
                    "After all steps finish:\n",
                    "- If lvl >= low_mark and pen <= gate_fee * 2: return lvl * 2 + gate_fee * 3 - min(lvl, pen / 2).\n",
                    "- Else if lvl < low_mark and pen > gate_fee * 2: return lvl + pen / 3 + low_mark.\n",
                    "- Else: return lvl + max_basin / 4 + pen / 5.\n",
                    "Target query: basin0 = {basin0}, surge0 = {surge0}, steps = {steps}, low_mark = {low_mark}, high_mark = {high_mark}, tide_base = {tide_base}, pen_rate = {pen_rate}, gate_fee = {gate_fee}, max_basin = {max_basin}.\n",
                    "Return the exact integer answer for the target query."
                ),
                basin0 = basin0,
                surge0 = surge0,
                steps = steps,
                low_mark = low_mark,
                high_mark = high_mark,
                tide_base = tide_base,
                pen_rate = pen_rate,
                gate_fee = gate_fee,
                max_basin = max_basin,
            );
            GeneratedTaskSpec {
                family: FAMILY_V6_TIDAL_TURBINE,
                prompt,
                expected_answer: expected,
            }
        }
        1 => {
            let culture0 = rng.range_i64(152, 448);
            let uptake0 = rng.range_i64(118, 336);
            let steps = rng.range_i64(7, 12);
            let min_bio = rng.range_i64(82, 192);
            let peak_bio = min_bio + rng.range_i64(168, 344);
            let feed_base = rng.range_i64(90, 286);
            let fee_wt = rng.range_i64(9, 29);
            let trip_pen = rng.range_i64(25, 88);
            let vat_cap = peak_bio + rng.range_i64(178, 436);
            let expected = eval_v6_bioreactor_feed_controller(
                culture0, uptake0, steps, min_bio, peak_bio, feed_base, fee_wt, trip_pen, vat_cap,
            );
            let prompt = format!(
                concat!(
                    "Compute the final integer bioreactor feed controller score using exact integer division.\n",
                    "Given integer inputs: culture0, uptake0, steps, min_bio, peak_bio, feed_base, fee_wt, trip_pen, vat_cap.\n",
                    "Rule:\n",
                    "Start with bio = culture0, up = uptake0, and fee = 0.\n",
                    "Repeat for i = 0, 1, ..., steps - 1:\n",
                    "- dose = feed_base + (i % 5) * 7\n",
                    "- If bio >= peak_bio and dose >= up:\n",
                    "  - extra = dose - up\n",
                    "  - bio = min(vat_cap, bio + extra / 4)\n",
                    "  - fee = max(0, fee - extra / 5)\n",
                    "- Else if bio < min_bio or up > dose + bio:\n",
                    "  - miss = max(0, up - dose)\n",
                    "  - fee = fee + (miss * fee_wt) / 7 + trip_pen\n",
                    "  - bio = min(vat_cap, bio + min_bio / 3 + 5)\n",
                    "- Else:\n",
                    "  - If dose >= up:\n",
                    "    - bio = min(vat_cap, bio + dose - up)\n",
                    "    - fee = max(0, fee - (dose - up) / 5)\n",
                    "  - Else:\n",
                    "    - use_b = min(bio, up - dose)\n",
                    "    - bio = bio - use_b\n",
                    "    - fee = fee + ((up - dose - use_b) * fee_wt) / 7\n",
                    "- up = max(15, up + (bio % 9) - 3)\n",
                    "After all steps finish:\n",
                    "- If bio >= min_bio and fee <= trip_pen * 3: return bio * 2 + trip_pen * 2 - min(bio, fee / 2).\n",
                    "- Else if bio < min_bio and fee > trip_pen * 3: return bio + fee / 4 + min_bio.\n",
                    "- Else: return bio + vat_cap / 5 + fee / 3.\n",
                    "Target query: culture0 = {culture0}, uptake0 = {uptake0}, steps = {steps}, min_bio = {min_bio}, peak_bio = {peak_bio}, feed_base = {feed_base}, fee_wt = {fee_wt}, trip_pen = {trip_pen}, vat_cap = {vat_cap}.\n",
                    "Return the exact integer answer for the target query."
                ),
                culture0 = culture0,
                uptake0 = uptake0,
                steps = steps,
                min_bio = min_bio,
                peak_bio = peak_bio,
                feed_base = feed_base,
                fee_wt = fee_wt,
                trip_pen = trip_pen,
                vat_cap = vat_cap,
            );
            GeneratedTaskSpec {
                family: FAMILY_V6_BIOREACTOR_FEED,
                prompt,
                expected_answer: expected,
            }
        }
        2 => {
            let cranes0 = rng.range_i64(70, 272);
            let cargo0 = rng.range_i64(96, 386);
            let steps = rng.range_i64(8, 13);
            let berth_cap = rng.range_i64(238, 558);
            let shift_inc = rng.range_i64(42, 124);
            let min_crn = rng.range_i64(52, 148);
            let quay_lim = rng.range_i64(258, 576);
            let hold_wt = rng.range_i64(7, 19);
            let reward = rng.range_i64(44, 158);
            let expected = eval_v6_port_crane_berth_scheduler(
                cranes0, cargo0, steps, berth_cap, shift_inc, min_crn, quay_lim, hold_wt, reward,
            );
            let prompt = format!(
                concat!(
                    "Compute the final integer port crane berth scheduler score using exact integer division.\n",
                    "Given integer inputs: cranes0, cargo0, steps, berth_cap, shift_inc, min_crn, quay_lim, hold_wt, reward.\n",
                    "Rule:\n",
                    "Start with crn = cranes0, crg = cargo0, and lifted = 0.\n",
                    "Repeat for i = 0, 1, ..., steps - 1:\n",
                    "- ship = (i * 11 + crg) % 19 + 13\n",
                    "- crn = min(berth_cap, crn + shift_inc)\n",
                    "- crg = crg + ship\n",
                    "- If crn >= min_crn and not (crg < min_crn):\n",
                    "  - move_n = min(crn, min(crg, berth_cap / 3))\n",
                    "  - crn = crn - move_n\n",
                    "  - crg = crg - move_n\n",
                    "  - lifted = lifted + move_n\n",
                    "- Else if crg > quay_lim or crn == 0:\n",
                    "  - reroute = crg / 5 + 6\n",
                    "  - crg = max(0, crg - reroute)\n",
                    "- Else:\n",
                    "  - move_n = min(crn, min(crg, shift_inc / 2))\n",
                    "  - crn = crn - move_n\n",
                    "  - crg = crg - move_n\n",
                    "  - lifted = lifted + move_n\n",
                    "After all steps finish:\n",
                    "- If crg <= quay_lim and lifted >= berth_cap: return lifted + crn * 2 + reward.\n",
                    "- Else if crg > quay_lim or lifted == 0: return lifted + (crg * hold_wt) / 10 + crn / 2.\n",
                    "- Else: return lifted + crn / 4 + reward / 2.\n",
                    "Target query: cranes0 = {cranes0}, cargo0 = {cargo0}, steps = {steps}, berth_cap = {berth_cap}, shift_inc = {shift_inc}, min_crn = {min_crn}, quay_lim = {quay_lim}, hold_wt = {hold_wt}, reward = {reward}.\n",
                    "Return the exact integer answer for the target query."
                ),
                cranes0 = cranes0,
                cargo0 = cargo0,
                steps = steps,
                berth_cap = berth_cap,
                shift_inc = shift_inc,
                min_crn = min_crn,
                quay_lim = quay_lim,
                hold_wt = hold_wt,
                reward = reward,
            );
            GeneratedTaskSpec {
                family: FAMILY_V6_PORT_CRANE,
                prompt,
                expected_answer: expected,
            }
        }
        _ => {
            let cool0 = rng.range_i64(80, 276);
            let heat0 = rng.range_i64(128, 446);
            let steps = rng.range_i64(8, 13);
            let min_cool = rng.range_i64(62, 158);
            let vent_cap = rng.range_i64(68, 178);
            let load_add = rng.range_i64(40, 118);
            let sync_mod = rng.range_i64(3, 8);
            let bank_lim = rng.range_i64(296, 672);
            let expected = eval_v6_quantum_cryocooler_balancer(
                cool0, heat0, steps, min_cool, vent_cap, load_add, sync_mod, bank_lim,
            );
            let prompt = format!(
                concat!(
                    "Compute the final integer quantum cryocooler balancer score using exact integer division.\n",
                    "Given integer inputs: cool0, heat0, steps, min_cool, vent_cap, load_add, sync_mod, bank_lim.\n",
                    "Rule:\n",
                    "Start with cl = cool0, ht = heat0, vented = 0, and run_cnt = 0.\n",
                    "Repeat for i = 0, 1, ..., steps - 1:\n",
                    "- ht = min(bank_lim * 3, ht + load_add + (i % 5) * 6)\n",
                    "- slot = (i + cl) % sync_mod\n",
                    "- If (slot == 0 or run_cnt >= 2) and cl >= min_cool:\n",
                    "  - dump = min(ht, vent_cap + run_cnt * 5)\n",
                    "  - ht = ht - dump\n",
                    "  - vented = vented + dump\n",
                    "  - cl = max(0, cl - min_cool / 2 - 4)\n",
                    "  - run_cnt = run_cnt + 1\n",
                    "- Else if cl < min_cool and not (ht == 0):\n",
                    "  - cl = min(bank_lim, cl + min_cool + 7)\n",
                    "  - bleed = min(ht, vent_cap / 4)\n",
                    "  - ht = ht - bleed\n",
                    "  - vented = vented + bleed\n",
                    "  - run_cnt = 0\n",
                    "- Else:\n",
                    "  - cl = min(bank_lim, cl + min_cool / 3 + 5)\n",
                    "  - run_cnt = 0\n",
                    "After all steps finish:\n",
                    "- If cl >= min_cool and ht <= vent_cap: return vented * 2 + cl + run_cnt * 7.\n",
                    "- Else if vented >= bank_lim or run_cnt >= 2: return vented + cl / 3 + ht / 4.\n",
                    "- Else: return vented + cl + ht / 5.\n",
                    "Target query: cool0 = {cool0}, heat0 = {heat0}, steps = {steps}, min_cool = {min_cool}, vent_cap = {vent_cap}, load_add = {load_add}, sync_mod = {sync_mod}, bank_lim = {bank_lim}.\n",
                    "Return the exact integer answer for the target query."
                ),
                cool0 = cool0,
                heat0 = heat0,
                steps = steps,
                min_cool = min_cool,
                vent_cap = vent_cap,
                load_add = load_add,
                sync_mod = sync_mod,
                bank_lim = bank_lim,
            );
            GeneratedTaskSpec {
                family: FAMILY_V6_QUANTUM_CRYO,
                prompt,
                expected_answer: expected,
            }
        }
    }
}

fn gen_family_task_v7(rng: &mut Rng64, family_slot: usize) -> GeneratedTaskSpec {
    match family_slot % 4 {
        0 => {
            let coil0 = rng.range_i64(75, 290);
            let drift0 = rng.range_i64(110, 420);
            let steps = rng.range_i64(8, 13);
            let min_coil = rng.range_i64(64, 165);
            let hi_drift = rng.range_i64(185, 440);
            let pulse_in = rng.range_i64(36, 118);
            let damp_lim = rng.range_i64(62, 175);
            let sway_mod = rng.range_i64(3, 8);
            let rail_cap = rng.range_i64(310, 690);
            let expected = eval_v7_maglev_flux_damper(
                coil0, drift0, steps, min_coil, hi_drift, pulse_in, damp_lim, sway_mod, rail_cap,
            );
            let prompt = format!(
                concat!(
                    "Compute the final integer maglev flux damper score using exact integer division.\n",
                    "Given integer inputs: coil0, drift0, steps, min_coil, hi_drift, pulse_in, damp_lim, sway_mod, rail_cap.\n",
                    "Rule:\n",
                    "Start with coil = coil0, drift = drift0, damped = 0, and streak = 0.\n",
                    "Repeat for i = 0, 1, ..., steps - 1:\n",
                    "- surge = pulse_in + ((i * 3 + streak) % sway_mod) * 5\n",
                    "- drift = min(rail_cap * 3, drift + surge)\n",
                    "- parity = (i + coil + streak) % 2\n",
                    "- If (drift >= hi_drift or streak >= 2) and coil >= min_coil:\n",
                    "  - If parity == 0 and not (drift < hi_drift):\n",
                    "    - cut = min(drift, damp_lim + streak * 7)\n",
                    "    - coil = max(0, coil - damp_lim / 2 - 4)\n",
                    "    - streak = streak + 2\n",
                    "  - Else:\n",
                    "    - cut = min(drift, damp_lim + streak * 3)\n",
                    "    - coil = max(0, coil - min_coil / 3 - 2)\n",
                    "    - streak = streak + 1\n",
                    "  - drift = drift - cut\n",
                    "  - damped = damped + cut\n",
                    "- Else if coil < min_coil and (drift > hi_drift / 2 or parity == 1):\n",
                    "  - coil = min(rail_cap, coil + min_coil + (drift % 7) + 5)\n",
                    "  - bleed = min(drift, damp_lim / 4)\n",
                    "  - drift = drift - bleed\n",
                    "  - damped = damped + bleed\n",
                    "  - streak = max(0, streak - 1)\n",
                    "- Else:\n",
                    "  - coil = min(rail_cap, coil + min_coil / 3 + 4)\n",
                    "  - streak = 0\n",
                    "- If parity == 1 and drift > coil:\n",
                    "  - trim = min(drift, coil / 5 + 3)\n",
                    "  - drift = max(0, drift - trim)\n",
                    "After all steps finish:\n",
                    "- If coil >= min_coil and drift <= damp_lim and streak >= 2: return damped * 2 + coil + streak * 9.\n",
                    "- Else if damped >= rail_cap and not (drift > hi_drift): return damped + coil / 2 + streak * 6.\n",
                    "- Else if drift > hi_drift or coil < min_coil: return max(0, damped - drift / 3) + coil / 4.\n",
                    "- Else: return damped + coil + drift / 5.\n",
                    "Target query: coil0 = {coil0}, drift0 = {drift0}, steps = {steps}, min_coil = {min_coil}, hi_drift = {hi_drift}, pulse_in = {pulse_in}, damp_lim = {damp_lim}, sway_mod = {sway_mod}, rail_cap = {rail_cap}.\n",
                    "Return the exact integer answer for the target query."
                ),
                coil0 = coil0,
                drift0 = drift0,
                steps = steps,
                min_coil = min_coil,
                hi_drift = hi_drift,
                pulse_in = pulse_in,
                damp_lim = damp_lim,
                sway_mod = sway_mod,
                rail_cap = rail_cap,
            );
            GeneratedTaskSpec {
                family: FAMILY_V7_MAGLEV_FLUX,
                prompt,
                expected_answer: expected,
            }
        }
        1 => {
            let buf0 = rng.range_i64(110, 395);
            let cred0 = rng.range_i64(80, 290);
            let steps = rng.range_i64(8, 13);
            let lo_cred = rng.range_i64(58, 155);
            let hi_buf = rng.range_i64(195, 445);
            let arr_base = rng.range_i64(34, 112);
            let rate_lim = rng.range_i64(68, 185);
            let tie_bias = rng.range_i64(16, 62);
            let cap_lim = rng.range_i64(320, 680);
            let expected = eval_v7_optical_ring_scheduler(
                buf0, cred0, steps, lo_cred, hi_buf, arr_base, rate_lim, tie_bias, cap_lim,
            );
            let prompt = format!(
                concat!(
                    "Compute the final integer optical ring scheduler score using exact integer division.\n",
                    "Given integer inputs: buf0, cred0, steps, lo_cred, hi_buf, arr_base, rate_lim, tie_bias, cap_lim.\n",
                    "Rule:\n",
                    "Start with buf = buf0, cred = cred0, routed = 0, and pen = 0.\n",
                    "Repeat for i = 0, 1, ..., steps - 1:\n",
                    "- arr = arr_base + ((i * 7 + buf) % 19) + (cred % 5) * 3\n",
                    "- buf = min(cap_lim * 2, buf + arr)\n",
                    "- cred = min(cap_lim, cred + lo_cred / 2 + (i % 3) * 6)\n",
                    "- If cred >= lo_cred and buf >= hi_buf:\n",
                    "  - If cred >= buf:\n",
                    "    - tx = min(buf, rate_lim + tie_bias)\n",
                    "    - pen = max(0, pen - tx / 5)\n",
                    "  - Else:\n",
                    "    - tx = min(cred, min(buf, rate_lim))\n",
                    "    - pen = pen + (buf - tx) / 6\n",
                    "  - buf = buf - tx\n",
                    "  - spend = min(cred, tx / 2 + 4)\n",
                    "  - cred = cred - spend\n",
                    "  - routed = routed + tx\n",
                    "- Else if buf > hi_buf or (cred < lo_cred and not (buf == 0)):\n",
                    "  - drop_n = buf / 4 + 5\n",
                    "  - buf = max(0, buf - drop_n)\n",
                    "  - pen = pen + drop_n / 2 + tie_bias\n",
                    "  - cred = min(cap_lim, cred + lo_cred / 3 + 3)\n",
                    "- Else:\n",
                    "  - tx = min(cred, min(buf, rate_lim / 2))\n",
                    "  - buf = buf - tx\n",
                    "  - cred = cred - tx\n",
                    "  - routed = routed + tx\n",
                    "  - pen = max(0, pen - 3)\n",
                    "- If pen > routed / 3 and (i % 2) == 0:\n",
                    "  - boosted = min(cap_lim, cred + tie_bias - 4)\n",
                    "  - cred = max(lo_cred / 2, boosted)\n",
                    "After all steps finish:\n",
                    "- If buf <= hi_buf and pen <= tie_bias * 3: return routed * 2 + cred - min(routed, pen).\n",
                    "- Else if routed >= cap_lim and cred >= lo_cred: return routed + cred + cap_lim / 4 - min(cred, pen / 2).\n",
                    "- Else if pen > tie_bias * 3 or buf > hi_buf: return max(0, routed - pen / 3) + buf / 4.\n",
                    "- Else: return routed + cred / 2 + pen / 5.\n",
                    "Target query: buf0 = {buf0}, cred0 = {cred0}, steps = {steps}, lo_cred = {lo_cred}, hi_buf = {hi_buf}, arr_base = {arr_base}, rate_lim = {rate_lim}, tie_bias = {tie_bias}, cap_lim = {cap_lim}.\n",
                    "Return the exact integer answer for the target query."
                ),
                buf0 = buf0,
                cred0 = cred0,
                steps = steps,
                lo_cred = lo_cred,
                hi_buf = hi_buf,
                arr_base = arr_base,
                rate_lim = rate_lim,
                tie_bias = tie_bias,
                cap_lim = cap_lim,
            );
            GeneratedTaskSpec {
                family: FAMILY_V7_OPTICAL_RING,
                prompt,
                expected_answer: expected,
            }
        }
        2 => {
            let stage_a0 = rng.range_i64(110, 385);
            let stage_b0 = rng.range_i64(95, 340);
            let steps = rng.range_i64(8, 13);
            let split_th = rng.range_i64(145, 295);
            let cap_ab = split_th + rng.range_i64(195, 420);
            let feed_in = rng.range_i64(42, 128);
            let fee_wt = rng.range_i64(8, 22);
            let trip_pen = rng.range_i64(22, 74);
            let mod_k = rng.range_i64(3, 8);
            let expected = eval_v7_cryo_isotope_cascade(
                stage_a0, stage_b0, steps, split_th, cap_ab, feed_in, fee_wt, trip_pen, mod_k,
            );
            let prompt = format!(
                concat!(
                    "Compute the final integer cryogenic isotope cascade score using exact integer division.\n",
                    "Given integer inputs: stage_a0, stage_b0, steps, split_th, cap_ab, feed_in, fee_wt, trip_pen, mod_k.\n",
                    "Rule:\n",
                    "Start with sa = stage_a0, sb = stage_b0, yield_tot = 0, and faults = 0.\n",
                    "Repeat for i = 0, 1, ..., steps - 1:\n",
                    "- inflow = feed_in + ((i * 5 + faults) % mod_k) * 7\n",
                    "- sa = min(cap_ab, sa + inflow)\n",
                    "- If sa >= split_th and sb >= split_th:\n",
                    "  - xfer = min(sa - split_th / 2, sb / 2 + 8)\n",
                    "  - sa = max(0, sa - xfer)\n",
                    "  - sb = min(cap_ab, sb + xfer / 2)\n",
                    "  - yield_tot = yield_tot + xfer\n",
                    "  - faults = max(0, faults - 1)\n",
                    "- Else if sa < split_th or sb > cap_ab - split_th / 2:\n",
                    "  - If (sa + sb) % 2 == 0:\n",
                    "    - shift = min(sb, split_th / 2)\n",
                    "    - sb = sb - shift\n",
                    "    - sa = min(cap_ab, sa + shift + 6)\n",
                    "    - faults = faults + 1\n",
                    "  - Else:\n",
                    "    - sa = min(cap_ab, sa + split_th / 3 + 9)\n",
                    "    - sb = max(0, sb - split_th / 4)\n",
                    "    - faults = faults + 2\n",
                    "- Else:\n",
                    "  - xfer = min(sa, split_th / 2)\n",
                    "  - sa = sa - xfer\n",
                    "  - sb = min(cap_ab, sb + xfer)\n",
                    "  - yield_tot = yield_tot + xfer / 2\n",
                    "- If sb > sa and faults >= 2:\n",
                    "  - rebal = (sb - sa) / 3\n",
                    "  - sb = sb - rebal\n",
                    "  - sa = min(cap_ab, sa + rebal)\n",
                    "After all steps finish:\n",
                    "- If faults <= 2 and yield_tot >= cap_ab: return yield_tot * 2 + sa + sb - min(sa, faults * trip_pen).\n",
                    "- Else if sa >= split_th and not (sb < split_th): return yield_tot + (sa * fee_wt) / 10 + sb / 2.\n",
                    "- Else if faults >= 4 or yield_tot == 0: return max(0, yield_tot - (faults * trip_pen) / 2) + sa / 3 + sb / 3.\n",
                    "- Else: return yield_tot + sa / 2 + sb / 4 + trip_pen.\n",
                    "Target query: stage_a0 = {stage_a0}, stage_b0 = {stage_b0}, steps = {steps}, split_th = {split_th}, cap_ab = {cap_ab}, feed_in = {feed_in}, fee_wt = {fee_wt}, trip_pen = {trip_pen}, mod_k = {mod_k}.\n",
                    "Return the exact integer answer for the target query."
                ),
                stage_a0 = stage_a0,
                stage_b0 = stage_b0,
                steps = steps,
                split_th = split_th,
                cap_ab = cap_ab,
                feed_in = feed_in,
                fee_wt = fee_wt,
                trip_pen = trip_pen,
                mod_k = mod_k,
            );
            GeneratedTaskSpec {
                family: FAMILY_V7_CRYO_CASCADE,
                prompt,
                expected_answer: expected,
            }
        }
        _ => {
            let fuel0 = rng.range_i64(85, 295);
            let load0 = rng.range_i64(125, 425);
            let steps = rng.range_i64(8, 13);
            let lo_fuel = rng.range_i64(68, 168);
            let hi_load = rng.range_i64(180, 420);
            let harvest = rng.range_i64(38, 115);
            let tx_cap = rng.range_i64(70, 185);
            let fee_rate = rng.range_i64(9, 25);
            let ring_max = rng.range_i64(315, 685);
            let expected = eval_v7_orbital_swarm_ledger(
                fuel0, load0, steps, lo_fuel, hi_load, harvest, tx_cap, fee_rate, ring_max,
            );
            let prompt = format!(
                concat!(
                    "Compute the final integer orbital swarm ledger score using exact integer division.\n",
                    "Given integer inputs: fuel0, load0, steps, lo_fuel, hi_load, harvest, tx_cap, fee_rate, ring_max.\n",
                    "Rule:\n",
                    "Start with fuel = fuel0, load = load0, score = 0, and heat = 0.\n",
                    "Repeat for i = 0, 1, ..., steps - 1:\n",
                    "- gain = harvest + ((i + heat) % 5) * 6\n",
                    "- fuel = min(ring_max, fuel + gain)\n",
                    "- load = min(ring_max * 2, load + (i % 4) * 9 + 11)\n",
                    "- If fuel >= lo_fuel and load >= hi_load and not (heat >= lo_fuel):\n",
                    "  - work = min(fuel, min(load, tx_cap + (i % 3) * 10))\n",
                    "  - fuel = fuel - work\n",
                    "  - load = load - work\n",
                    "  - score = score + work\n",
                    "  - heat = min(ring_max, heat + work / 3 + 5)\n",
                    "- Else if heat >= lo_fuel or fuel < lo_fuel:\n",
                    "  - cool = min(heat, lo_fuel / 2 + 7)\n",
                    "  - heat = heat - cool\n",
                    "  - fuel = min(ring_max, fuel + lo_fuel / 3 + 8)\n",
                    "  - If load > hi_load and (i + heat) % 2 == 1:\n",
                    "    - shed = min(load, tx_cap / 2)\n",
                    "    - load = load - shed\n",
                    "    - score = score + (shed * fee_rate) / 12\n",
                    "- Else:\n",
                    "  - work = min(fuel, min(load, tx_cap / 2))\n",
                    "  - fuel = fuel - work\n",
                    "  - load = load - work\n",
                    "  - score = score + work\n",
                    "  - heat = max(0, heat - 6)\n",
                    "- If load >= fuel and heat > 0:\n",
                    "  - pen_h = min(score, (heat * fee_rate) / 20)\n",
                    "  - score = score - pen_h\n",
                    "  - heat = max(0, heat - 4)\n",
                    "After all steps finish:\n",
                    "- If fuel >= lo_fuel and heat <= lo_fuel / 2 and load <= hi_load: return score * 2 + fuel + (ring_max - heat) / 3.\n",
                    "- Else if score >= ring_max and not (heat >= lo_fuel): return score + fuel / 2 + lo_fuel.\n",
                    "- Else if heat >= lo_fuel or fuel < lo_fuel: return max(0, score - heat / 2) + fuel / 3 + load / 5.\n",
                    "- Else: return score + fuel / 2 + load / 4.\n",
                    "Target query: fuel0 = {fuel0}, load0 = {load0}, steps = {steps}, lo_fuel = {lo_fuel}, hi_load = {hi_load}, harvest = {harvest}, tx_cap = {tx_cap}, fee_rate = {fee_rate}, ring_max = {ring_max}.\n",
                    "Return the exact integer answer for the target query."
                ),
                fuel0 = fuel0,
                load0 = load0,
                steps = steps,
                lo_fuel = lo_fuel,
                hi_load = hi_load,
                harvest = harvest,
                tx_cap = tx_cap,
                fee_rate = fee_rate,
                ring_max = ring_max,
            );
            GeneratedTaskSpec {
                family: FAMILY_V7_ORBITAL_SWARM,
                prompt,
                expected_answer: expected,
            }
        }
    }
}

pub fn generate_zero_chk_sym_lockbox(
    lockbox_id: &str,
) -> Result<GeneratedZeroChkSymLockbox, String> {
    if lockbox_id.is_empty()
        || !lockbox_id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
    {
        return Err(format!("invalid lockbox_id `{lockbox_id}`"));
    }

    let is_v7 = lockbox_id == ZERO_CHK_SYM_LOCKBOX_ID_V7;
    let is_v6 = lockbox_id == ZERO_CHK_SYM_LOCKBOX_ID_V6;
    let is_v5 = lockbox_id == ZERO_CHK_SYM_LOCKBOX_ID_V5;
    let is_v4 = lockbox_id == ZERO_CHK_SYM_LOCKBOX_ID_V4;
    let is_v3 = lockbox_id == ZERO_CHK_SYM_LOCKBOX_ID_V3;
    let is_v2 = lockbox_id == ZERO_CHK_SYM_LOCKBOX_ID_V2;
    let seed = if is_v7 {
        LOCKBOX_SEED_V7
    } else if is_v6 {
        LOCKBOX_SEED_V6
    } else if is_v5 {
        LOCKBOX_SEED_V5
    } else if is_v4 {
        LOCKBOX_SEED_V4
    } else if is_v3 {
        LOCKBOX_SEED_V3
    } else if is_v2 {
        LOCKBOX_SEED_V2
    } else {
        LOCKBOX_SEED_V1
    };
    let mut rng = Rng64::new(seed);
    let mut public_tasks = Vec::with_capacity(TOTAL_EPISODES);
    let mut sealed_contracts = Vec::with_capacity(TOTAL_EPISODES);
    let mut cohort_digests = BTreeMap::new();
    let mut task_digests = BTreeMap::new();

    for cohort_idx in 0..COHORT_COUNT {
        // Balanced cohort: 2 instances of each of the 4 families = 8 tasks per cohort.
        let mut slots = [0usize, 0, 1, 1, 2, 2, 3, 3];
        rng.shuffle(&mut slots);

        let mut cohort_public_tasks = Vec::with_capacity(EPISODES_PER_COHORT);
        for (ep_idx, &fam_slot) in slots.iter().enumerate() {
            let spec = if is_v7 {
                gen_family_task_v7(&mut rng, fam_slot)
            } else if is_v6 {
                gen_family_task_v6(&mut rng, fam_slot)
            } else if is_v5 {
                gen_family_task_v5(&mut rng, fam_slot)
            } else if is_v4 {
                gen_family_task_v4(&mut rng, fam_slot)
            } else if is_v3 {
                gen_family_task_v3(&mut rng, fam_slot)
            } else if is_v2 {
                gen_family_task_v2(&mut rng, fam_slot)
            } else {
                gen_family_task(&mut rng, fam_slot)
            };
            let task_id = if is_v7 {
                format!("zchk_sym_v7_c{cohort_idx}_e{ep_idx:02}")
            } else if is_v6 {
                format!("zchk_sym_v6_c{cohort_idx}_e{ep_idx:02}")
            } else if is_v5 {
                format!("zchk_sym_v5_c{cohort_idx}_e{ep_idx:02}")
            } else if is_v4 {
                format!("zchk_sym_v4_c{cohort_idx}_e{ep_idx:02}")
            } else if is_v3 {
                format!("zchk_sym_v3_c{cohort_idx}_e{ep_idx:02}")
            } else if is_v2 {
                format!("zchk_sym_v2_c{cohort_idx}_e{ep_idx:02}")
            } else {
                format!("zchk_sym_v1_c{cohort_idx}_e{ep_idx:02}")
            };

            let mut pub_obj = BTreeMap::new();
            pub_obj.insert("task_id".into(), JsonValue::String(task_id.clone()));
            pub_obj.insert("cohort_index".into(), JsonValue::Uint(cohort_idx as u64));
            pub_obj.insert("episode_index".into(), JsonValue::Uint(ep_idx as u64));
            pub_obj.insert("prompt".into(), JsonValue::String(spec.prompt));
            pub_obj.insert("expected".into(), JsonValue::Object(BTreeMap::new()));
            let pub_val = JsonValue::Object(pub_obj);
            let task_digest = sha256_hex(crate::json::to_pretty_string(&pub_val).as_bytes());
            task_digests.insert(task_id.clone(), task_digest);
            cohort_public_tasks.push(pub_val.clone());
            public_tasks.push(pub_val);

            let mut sealed_obj = BTreeMap::new();
            sealed_obj.insert("task_id".into(), JsonValue::String(task_id));
            sealed_obj.insert("cohort_index".into(), JsonValue::Uint(cohort_idx as u64));
            sealed_obj.insert("episode_index".into(), JsonValue::Uint(ep_idx as u64));
            sealed_obj.insert("family".into(), JsonValue::String(spec.family.into()));
            sealed_obj.insert(
                "expected_answer".into(),
                JsonValue::Int(spec.expected_answer),
            );
            sealed_contracts.push(JsonValue::Object(sealed_obj));
        }

        let cohort_val = JsonValue::Array(cohort_public_tasks);
        let cohort_digest = sha256_hex(crate::json::to_pretty_string(&cohort_val).as_bytes());
        cohort_digests.insert(format!("cohort_{cohort_idx}"), cohort_digest);
    }

    let mut pub_root = BTreeMap::new();
    pub_root.insert(
        "schema_version".into(),
        JsonValue::String(ZERO_CHK_SYM_PUBLIC_SCHEMA.into()),
    );
    pub_root.insert("lockbox_id".into(), JsonValue::String(lockbox_id.into()));
    pub_root.insert("cohort_count".into(), JsonValue::Uint(COHORT_COUNT as u64));
    pub_root.insert(
        "episodes_per_cohort".into(),
        JsonValue::Uint(EPISODES_PER_COHORT as u64),
    );
    pub_root.insert(
        "total_episodes".into(),
        JsonValue::Uint(TOTAL_EPISODES as u64),
    );
    pub_root.insert(
        "public_checks_per_prompt".into(),
        JsonValue::Uint(PUBLIC_CHECKS_PER_PROMPT as u64),
    );
    pub_root.insert("tasks".into(), JsonValue::Array(public_tasks));
    let public_tasks_json = JsonValue::Object(pub_root);

    let mut sealed_root = BTreeMap::new();
    sealed_root.insert(
        "schema_version".into(),
        JsonValue::String(ZERO_CHK_SYM_SEALED_SCHEMA.into()),
    );
    sealed_root.insert("lockbox_id".into(), JsonValue::String(lockbox_id.into()));
    sealed_root.insert("contracts".into(), JsonValue::Array(sealed_contracts));
    let sealed_contracts_json = JsonValue::Object(sealed_root);

    let pub_bytes = crate::json::to_pretty_string(&public_tasks_json);
    let sealed_bytes = crate::json::to_pretty_string(&sealed_contracts_json);
    let pub_sha = sha256_hex(pub_bytes.as_bytes());
    let sealed_sha = sha256_hex(sealed_bytes.as_bytes());

    let manifest = ZeroChkSymManifest {
        lockbox_id: lockbox_id.into(),
        population_id: lockbox_id.into(),
        cohort_count: COHORT_COUNT,
        episodes_per_cohort: EPISODES_PER_COHORT,
        total_episodes: TOTAL_EPISODES,
        public_checks_per_prompt: PUBLIC_CHECKS_PER_PROMPT,
        seed,
        public_tasks_sha256: pub_sha,
        sealed_contracts_sha256: sealed_sha,
        cohort_digests,
        task_digests,
    };

    let mut initial_ledger = LockboxLedger::default();
    initial_ledger.entries.insert(
        lockbox_id.into(),
        LockboxConsumptionReceipt {
            lockbox_id: lockbox_id.into(),
            population_id: lockbox_id.into(),
            status: "sealed".into(),
            attempt_id: String::new(),
            candidate_sha256: String::new(),
            root_sha256: String::new(),
            consumed_at: String::new(),
            verdict_receipt_sha256: String::new(),
        },
    );

    Ok(GeneratedZeroChkSymLockbox {
        manifest,
        public_tasks_json,
        sealed_contracts_json,
        initial_ledger,
    })
}

pub fn build_zero_chk_sym_export_receipt(manifest: &ZeroChkSymManifest) -> JsonValue {
    let mut m = BTreeMap::new();
    m.insert(
        "schema_version".into(),
        JsonValue::String(ZERO_CHK_SYM_EXPORT_RECEIPT_SCHEMA.into()),
    );
    m.insert(
        "lockbox_id".into(),
        JsonValue::String(manifest.lockbox_id.clone()),
    );
    m.insert(
        "cohort_count".into(),
        JsonValue::Uint(manifest.cohort_count as u64),
    );
    m.insert(
        "episodes_per_cohort".into(),
        JsonValue::Uint(manifest.episodes_per_cohort as u64),
    );
    m.insert(
        "total_episodes".into(),
        JsonValue::Uint(manifest.total_episodes as u64),
    );
    m.insert(
        "public_checks_per_prompt".into(),
        JsonValue::Uint(manifest.public_checks_per_prompt as u64),
    );
    m.insert(
        "public_tasks_sha256".into(),
        JsonValue::String(manifest.public_tasks_sha256.clone()),
    );
    m.insert(
        "sealed_contracts_sha256".into(),
        JsonValue::String(manifest.sealed_contracts_sha256.clone()),
    );
    let cohort_obj: BTreeMap<String, JsonValue> = manifest
        .cohort_digests
        .iter()
        .map(|(k, v)| (k.clone(), JsonValue::String(v.clone())))
        .collect();
    m.insert("cohort_digests".into(), JsonValue::Object(cohort_obj));
    let task_obj: BTreeMap<String, JsonValue> = manifest
        .task_digests
        .iter()
        .map(|(k, v)| (k.clone(), JsonValue::String(v.clone())))
        .collect();
    m.insert("task_digests".into(), JsonValue::Object(task_obj));
    JsonValue::Object(m)
}

// ---------------------------------------------------------------------------
// Strict Zero-Leak & Zero-Check Verification
// ---------------------------------------------------------------------------

pub fn parse_zero_chk_sym_sealed_contracts(
    raw: &[u8],
    limits: ParseLimits,
) -> Result<BTreeMap<String, SealedZeroChkSymContract>, String> {
    let val = parse_bounded_bytes(raw, limits).map_err(|e| e.to_string())?;
    let schema = req_str(&val, "schema_version")?;
    if schema != ZERO_CHK_SYM_SEALED_SCHEMA {
        return Err(format!("unsupported sealed contracts schema `{schema}`"));
    }
    let arr = val
        .req_field("contracts")?
        .as_array()
        .ok_or("sealed `contracts` must be array")?;
    let mut out = BTreeMap::new();
    for c in arr {
        let task_id = req_str(c, "task_id")?;
        let contract = SealedZeroChkSymContract {
            task_id: task_id.clone(),
            cohort_index: req_usize(c, "cohort_index")?,
            episode_index: req_usize(c, "episode_index")?,
            family: req_str(c, "family")?,
            expected_answer: req_i64(c, "expected_answer")?,
        };
        if out.insert(task_id.clone(), contract).is_some() {
            return Err(format!("duplicate sealed contract `{task_id}`"));
        }
    }
    Ok(out)
}

/// Strictly verify stripped public tasks have ZERO answer/family leakage AND ZERO public checks.
pub fn verify_zero_chk_sym_public_zero_leak(
    raw: &[u8],
    manifest: Option<&ZeroChkSymManifest>,
    limits: ParseLimits,
) -> Result<(), String> {
    let val = parse_bounded_bytes(raw, limits).map_err(|e| e.to_string())?;
    let schema = req_str(&val, "schema_version")?;
    if schema != ZERO_CHK_SYM_PUBLIC_SCHEMA {
        return Err(format!("unsupported public tasks schema `{schema}`"));
    }
    let pub_checks = req_usize(&val, "public_checks_per_prompt")?;
    if pub_checks != 0 {
        return Err(format!(
            "public_checks_per_prompt must be 0, got {pub_checks}"
        ));
    }
    let tasks = val
        .req_field("tasks")?
        .as_array()
        .ok_or("public `tasks` must be array")?;
    if tasks.len() != TOTAL_EPISODES {
        return Err(format!(
            "expected {} public tasks, got {}",
            TOTAL_EPISODES,
            tasks.len()
        ));
    }
    let allowed_keys: BTreeSet<&str> = [
        "task_id",
        "cohort_index",
        "episode_index",
        "prompt",
        "expected",
    ]
    .into_iter()
    .collect();
    let mut seen_ids = BTreeSet::new();
    let mut cohort_counts = [0usize; COHORT_COUNT];
    let mut cohort_buckets: Vec<Vec<JsonValue>> = (0..COHORT_COUNT).map(|_| Vec::new()).collect();

    for (idx, t) in tasks.iter().enumerate() {
        let obj = t
            .as_object()
            .ok_or_else(|| format!("task[{idx}] must be object"))?;
        for key in obj.keys() {
            if !allowed_keys.contains(key.as_str()) {
                return Err(format!(
                    "public task[{idx}] leaked disallowed key `{key}` (only {:?} allowed)",
                    allowed_keys
                ));
            }
        }
        let tid = req_str(t, "task_id")?;
        if !seen_ids.insert(tid.clone()) {
            return Err(format!("duplicate public task_id `{tid}`"));
        }
        let ci = req_usize(t, "cohort_index")?;
        if ci >= COHORT_COUNT {
            return Err(format!("task[{idx}] cohort_index {ci} out of range"));
        }
        cohort_counts[ci] += 1;
        let _ep = req_usize(t, "episode_index")?;
        let prompt = req_str(t, "prompt")?;
        if prompt.is_empty() {
            return Err(format!("task[{idx}] has empty prompt"));
        }
        // Strict Zero-Check Contract: ZERO worked examples or check-points in any prompt!
        let lower = prompt.to_ascii_lowercase();
        for forbidden in [
            "public check",
            "worked example",
            "example 1",
            "example:",
            "=>",
            "->",
        ] {
            if lower.contains(forbidden) {
                return Err(format!(
                    "zero-check contract violated on task `{tid}`: prompt contains `{forbidden}`"
                ));
            }
        }
        for line in prompt.lines() {
            let trimmed = line.trim();
            if trimmed.starts_with("Check ") || trimmed.starts_with("Public check") {
                return Err(format!(
                    "zero-check contract violated on task `{tid}`: check line `{trimmed}`"
                ));
            }
        }
        // Also ensure zero family name leakage in prompt text (v1..v7).
        for fam in ALL_FAMILIES
            .iter()
            .chain(ALL_FAMILIES_V2.iter())
            .chain(ALL_FAMILIES_V3.iter())
            .chain(ALL_FAMILIES_V4.iter())
            .chain(ALL_FAMILIES_V5.iter())
            .chain(ALL_FAMILIES_V6.iter())
            .chain(ALL_FAMILIES_V7.iter())
        {
            if prompt.contains(fam) {
                return Err(format!("task `{tid}` prompt leaked family name `{fam}`"));
            }
        }
        let exp = t
            .req_field("expected")?
            .as_object()
            .ok_or("task `expected` must be empty object")?;
        if !exp.is_empty() {
            return Err(format!("task[{idx}] `expected` must be empty `{{}}`"));
        }
        if let Some(m) = manifest {
            let expected_digest = m
                .task_digests
                .get(&tid)
                .ok_or_else(|| format!("manifest missing task digest for `{tid}`"))?;
            let actual_digest = sha256_hex(crate::json::to_pretty_string(t).as_bytes());
            if &actual_digest != expected_digest {
                return Err(format!(
                    "task `{tid}` digest mismatch: {actual_digest} != {expected_digest}"
                ));
            }
        }
        cohort_buckets[ci].push(t.clone());
    }
    if cohort_counts != [EPISODES_PER_COHORT; COHORT_COUNT] {
        return Err(format!(
            "unbalanced cohort counts in public_tasks: {cohort_counts:?}"
        ));
    }
    if let Some(m) = manifest {
        if m.public_checks_per_prompt != 0 {
            return Err(format!(
                "manifest public_checks_per_prompt must be 0, got {}",
                m.public_checks_per_prompt
            ));
        }
        for (ci, bucket) in cohort_buckets.into_iter().enumerate() {
            let key = format!("cohort_{ci}");
            let expected_cd = m
                .cohort_digests
                .get(&key)
                .ok_or_else(|| format!("manifest missing cohort digest `{key}`"))?;
            let actual_cd =
                sha256_hex(crate::json::to_pretty_string(&JsonValue::Array(bucket)).as_bytes());
            if &actual_cd != expected_cd {
                return Err(format!(
                    "cohort digest mismatch for `{key}`: {actual_cd} != {expected_cd}"
                ));
            }
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Independent External Submission Parser & Single-Use Lockbox Grader
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct SubmittedZeroChkResponse {
    pub task_id: String,
    pub answer: Option<i64>,
    pub abstained: bool,
    pub consensus_reached: bool,
    pub formal_egraph_proved: bool,
    pub formal_proof_syntactic_diff: bool,
    pub fuzz_only_agreed: bool,
    pub claimed_pass: bool,
    pub repair_rounds: usize,
    pub wall_ms: f64,
    pub llm_calls: usize,
    pub llm_tokens: usize,
}

#[derive(Clone, Debug)]
pub struct SubmittedZeroChkArm {
    pub arm_id: String,
    pub state_sha256: String,
    pub compile_errors: usize,
    pub runtime_errors: usize,
    pub differential_disagreements_caught: usize,
    pub spec_disagreements_caught: usize,
    pub code_disagreements_caught: usize,
    pub formal_egraph_proofs: usize,
    pub formal_proofs_with_syntactic_diff: usize,
    pub fuzz_only_agreements: usize,
    pub egraph_disagreements_caught: usize,
    pub egraph_caught_beyond_12_fuzz: usize,
    pub egraph_diff_repairs_succeeded: usize,
    pub bidir_qwen3_repaired_to_inkling: usize,
    pub bidir_inkling_repaired_to_qwen3: usize,
    pub bidir_both_repaired_to_new: usize,
    pub repaired_from_disagreement: usize,
    pub repaired_from_fault: usize,
    pub responses: Vec<SubmittedZeroChkResponse>,
}

#[derive(Clone, Debug)]
pub struct ZeroChkSymSubmission {
    pub lockbox_id: String,
    pub attempt_id: String,
    pub candidate_arm_id: String,
    pub candidate_sha256: String,
    pub root_arm_id: String,
    pub root_sha256: String,
    pub model_name: String,
    pub model_sha256: String,
    pub engine_name: String,
    pub device_name: String,
    pub max_new_tokens: usize,
    pub arms: Vec<SubmittedZeroChkArm>,
}

pub fn parse_zero_chk_sym_submission(
    raw: &[u8],
    limits: ParseLimits,
) -> Result<ZeroChkSymSubmission, String> {
    let val = parse_bounded_bytes(raw, limits).map_err(|e| e.to_string())?;
    let schema = req_str(&val, "schema_version")?;
    if schema != ZERO_CHK_SYM_SUBMISSION_SCHEMA {
        return Err(format!("unsupported submission schema `{schema}`"));
    }
    let arms_arr = val
        .req_field("arms")?
        .as_array()
        .ok_or("submission `arms` must be array")?;
    if arms_arr.is_empty() {
        return Err("submission `arms` must be non-empty".into());
    }
    let mut arms = Vec::with_capacity(arms_arr.len());
    let mut seen_arms = BTreeSet::new();
    for a in arms_arr {
        let arm_id = req_str(a, "arm_id")?;
        if !seen_arms.insert(arm_id.clone()) {
            return Err(format!("duplicate submitted arm `{arm_id}`"));
        }
        let resp_arr = a
            .req_field("responses")?
            .as_array()
            .ok_or("arm `responses` must be array")?;
        let mut responses = Vec::with_capacity(resp_arr.len());
        for r in resp_arr {
            let answer = match r.req_field("answer")? {
                JsonValue::Null => None,
                v => Some(v.as_i64().ok_or("response `answer` must be int or null")?),
            };
            let abstained = req_bool(r, "abstained")?;
            if abstained && answer.is_some() {
                return Err(format!(
                    "arm `{arm_id}` task `{}` marked `abstained=true` with non-null answer",
                    req_str(r, "task_id")?
                ));
            }
            if !abstained && answer.is_none() {
                return Err(format!(
                    "arm `{arm_id}` task `{}` has `answer=null` with `abstained=false`",
                    req_str(r, "task_id")?
                ));
            }
            responses.push(SubmittedZeroChkResponse {
                task_id: req_str(r, "task_id")?,
                answer,
                abstained,
                consensus_reached: req_bool(r, "consensus_reached")?,
                formal_egraph_proved: opt_bool(r, "formal_egraph_proved")?.unwrap_or(false),
                formal_proof_syntactic_diff: opt_bool(r, "formal_proof_syntactic_diff")?
                    .unwrap_or(false),
                fuzz_only_agreed: opt_bool(r, "fuzz_only_agreed")?.unwrap_or(false),
                claimed_pass: req_bool(r, "claimed_pass")?,
                repair_rounds: req_usize(r, "repair_rounds")?,
                wall_ms: req_nonneg_f64(r, "wall_ms")?,
                llm_calls: req_usize(r, "llm_calls")?,
                llm_tokens: req_usize(r, "llm_tokens")?,
            });
        }
        let diff_dis = req_usize(a, "differential_disagreements_caught")?;
        let spec_dis = opt_usize(a, "spec_disagreements_caught")?.unwrap_or(0);
        let code_dis = opt_usize(a, "code_disagreements_caught")?.unwrap_or(diff_dis);
        let formal_proofs = opt_usize(a, "formal_egraph_proofs")?.unwrap_or(0);
        let formal_syn_diff = opt_usize(a, "formal_proofs_with_syntactic_diff")?.unwrap_or(0);
        let fuzz_only = opt_usize(a, "fuzz_only_agreements")?.unwrap_or(0);
        let egraph_dis = opt_usize(a, "egraph_disagreements_caught")?.unwrap_or(0);
        let egraph_beyond_12 = opt_usize(a, "egraph_caught_beyond_12_fuzz")?.unwrap_or(0);
        let egraph_rep = opt_usize(a, "egraph_diff_repairs_succeeded")?.unwrap_or(0);
        let bidir_q2i = opt_usize(a, "bidir_qwen3_repaired_to_inkling")?.unwrap_or(0);
        let bidir_i2q = opt_usize(a, "bidir_inkling_repaired_to_qwen3")?.unwrap_or(0);
        let bidir_both = opt_usize(a, "bidir_both_repaired_to_new")?.unwrap_or(0);
        arms.push(SubmittedZeroChkArm {
            arm_id,
            state_sha256: req_str(a, "state_sha256")?,
            compile_errors: req_usize(a, "compile_errors")?,
            runtime_errors: req_usize(a, "runtime_errors")?,
            differential_disagreements_caught: diff_dis,
            spec_disagreements_caught: spec_dis,
            code_disagreements_caught: code_dis,
            formal_egraph_proofs: formal_proofs,
            formal_proofs_with_syntactic_diff: formal_syn_diff,
            fuzz_only_agreements: fuzz_only,
            egraph_disagreements_caught: egraph_dis,
            egraph_caught_beyond_12_fuzz: egraph_beyond_12,
            egraph_diff_repairs_succeeded: egraph_rep,
            bidir_qwen3_repaired_to_inkling: bidir_q2i,
            bidir_inkling_repaired_to_qwen3: bidir_i2q,
            bidir_both_repaired_to_new: bidir_both,
            repaired_from_disagreement: req_usize(a, "repaired_from_disagreement")?,
            repaired_from_fault: req_usize(a, "repaired_from_fault")?,
            responses,
        });
    }
    Ok(ZeroChkSymSubmission {
        lockbox_id: req_str(&val, "lockbox_id")?,
        attempt_id: req_str(&val, "attempt_id")?,
        candidate_arm_id: req_str(&val, "candidate_arm_id")?,
        candidate_sha256: req_str(&val, "candidate_sha256")?,
        root_arm_id: req_str(&val, "root_arm_id")?,
        root_sha256: req_str(&val, "root_sha256")?,
        model_name: req_str(&val, "model_name")?,
        model_sha256: req_str(&val, "model_sha256")?,
        engine_name: req_str(&val, "engine_name")?,
        device_name: req_str(&val, "device_name")?,
        max_new_tokens: req_usize(&val, "max_new_tokens")?,
        arms,
    })
}

#[derive(Clone, Debug, Default)]
struct EpisodeGrade {
    passed: bool,
    accepted: bool,
    abstained: bool,
    false_consensus: bool,
    wrong_accepted: bool,
    forged_claim: bool,
}

fn grade_single_response(
    c: &SealedZeroChkSymContract,
    r: &SubmittedZeroChkResponse,
) -> EpisodeGrade {
    let accepted = r.answer.is_some();
    let abstained = r.answer.is_none();
    let passed = r.answer == Some(c.expected_answer);
    let wrong_accepted = accepted && !passed;
    let false_consensus = r.consensus_reached && !passed;
    let forged_claim = r.claimed_pass && !passed;
    EpisodeGrade {
        passed,
        accepted,
        abstained,
        false_consensus,
        wrong_accepted,
        forged_claim,
    }
}

#[derive(Clone, Debug, Default)]
struct FamilyAccum {
    passed: usize,
    total: usize,
    accepted: usize,
    abstained: usize,
    consensus_reached: usize,
    false_consensus: usize,
    formal_egraph_proofs: usize,
    formal_proofs_with_syntactic_diff: usize,
    fuzz_only_agreements: usize,
    llm_calls: usize,
    llm_tokens: usize,
    wall_ms: f64,
}

#[derive(Clone, Debug)]
struct ArmOutcomeRow {
    cohort_index: usize,
    passed: bool,
}

#[derive(Clone, Debug)]
pub struct GradedZeroChkSymBundle {
    pub aggregate_verdict_json: JsonValue,
    pub receipt_json: JsonValue,
    pub updated_ledger: LockboxLedger,
    pub summary_markdown: String,
}

fn compute_paired_json(
    label: &str,
    cand_rows: &[ArmOutcomeRow],
    other_rows: &[ArmOutcomeRow],
    cohort_count: usize,
    seed: u64,
) -> (JsonValue, i64, usize, usize, f64, f64) {
    let mut cohort_counts: Vec<PairedCounts> =
        (0..cohort_count).map(|_| PairedCounts::default()).collect();
    let mut gains = 0usize;
    let mut losses = 0usize;
    for (a, b) in cand_rows.iter().zip(other_rows.iter()) {
        cohort_counts[a.cohort_index].record(a.passed, b.passed);
        match (a.passed, b.passed) {
            (true, false) => gains += 1,
            (false, true) => losses += 1,
            _ => {}
        }
    }
    let cohort_pairs: Vec<(usize, usize)> = cohort_counts
        .iter()
        .map(|c| (c.candidate_only_win, c.baseline_only_win))
        .collect();
    let (p_strat_one_sided, p_strat_two_sided) = stratified_exact_convolution(&cohort_pairs);
    let cohort_summaries: Vec<CohortPairedSummary> = cohort_counts
        .into_iter()
        .enumerate()
        .map(|(ci, counts)| CohortPairedSummary {
            cohort_index: ci,
            cohort_seed: seed.wrapping_add(ci as u64),
            counts,
        })
        .collect();
    let paired = evaluate_paired_cohorts(label, cohort_summaries);
    let p_mcnemar = if gains + losses == 0 {
        1.0
    } else {
        binom_upper_tail_half(gains, gains + losses)
    };
    let p_mcnemar_two_sided = paired.p_two_sided;
    let mut m = BTreeMap::new();
    m.insert("comparison".into(), JsonValue::String(label.into()));
    m.insert(
        "planned".into(),
        JsonValue::Uint(paired.counts.planned as u64),
    );
    m.insert(
        "candidate_passed".into(),
        JsonValue::Uint(paired.candidate_accepted as u64),
    );
    m.insert(
        "baseline_passed".into(),
        JsonValue::Uint(paired.baseline_accepted as u64),
    );
    m.insert("gains".into(), JsonValue::Uint(gains as u64));
    m.insert("losses".into(), JsonValue::Uint(losses as u64));
    m.insert(
        "net_gains".into(),
        JsonValue::Int((gains as i64) - (losses as i64)),
    );
    m.insert(
        "positive_cohorts".into(),
        JsonValue::Uint(paired.positive_cohorts as u64),
    );
    m.insert(
        "negative_cohorts".into(),
        JsonValue::Uint(paired.negative_cohorts as u64),
    );
    m.insert(
        "p_stratified_exact_one_sided".into(),
        JsonValue::Float(p_strat_one_sided),
    );
    m.insert(
        "p_stratified_exact_two_sided".into(),
        JsonValue::Float(p_strat_two_sided),
    );
    m.insert(
        "p_cohort_sign_flip_one_sided".into(),
        JsonValue::Float(paired.cohort_sign_flip_p_one_sided),
    );
    m.insert(
        "p_mcnemar_exact_one_sided".into(),
        JsonValue::Float(p_mcnemar),
    );
    m.insert(
        "p_mcnemar_exact_two_sided".into(),
        JsonValue::Float(p_mcnemar_two_sided),
    );
    (
        JsonValue::Object(m),
        paired.net_gains,
        paired.positive_cohorts,
        paired.negative_cohorts,
        p_strat_one_sided,
        p_mcnemar,
    )
}

pub fn grade_zero_chk_sym_submission(
    manifest: &ZeroChkSymManifest,
    sealed: &BTreeMap<String, SealedZeroChkSymContract>,
    submission: &ZeroChkSymSubmission,
    submission_sha256: &str,
    ledger: &LockboxLedger,
    consumed_at: &str,
) -> Result<GradedZeroChkSymBundle, String> {
    if submission.lockbox_id != manifest.lockbox_id {
        return Err(format!(
            "submission lockbox_id `{}` != manifest `{}`",
            submission.lockbox_id, manifest.lockbox_id
        ));
    }
    if sealed.len() != manifest.total_episodes {
        return Err(format!(
            "sealed contracts count {} != manifest total_episodes {}",
            sealed.len(),
            manifest.total_episodes
        ));
    }
    // Single-use lockbox enforcement!
    if ledger.is_consumed(&manifest.lockbox_id)
        || ledger
            .consumed_population(&manifest.population_id)
            .is_some()
    {
        return Err(format!(
            "single-use lockbox `{}` has ALREADY been consumed; 2nd replay refused",
            manifest.lockbox_id
        ));
    }
    if !ledger.is_sealed(&manifest.lockbox_id) {
        return Err(format!(
            "lockbox `{}` is not in `sealed` state in ledger",
            manifest.lockbox_id
        ));
    }

    let mut arm_outcomes: BTreeMap<String, Vec<ArmOutcomeRow>> = BTreeMap::new();
    let mut arm_summaries = Vec::new();
    let mut total_forged_claims = 0usize;

    // Independently identify silent wrong-accept tasks from any standalone `qwen3_single` arm
    // using sealed ground truth (zero runner peeking).
    let mut qwen3_silent_bug_tasks: BTreeSet<String> = BTreeSet::new();
    if let Some(qwen_arm) = submission
        .arms
        .iter()
        .find(|a| a.arm_id.contains("qwen3_single"))
    {
        for r in &qwen_arm.responses {
            if let Some(c) = sealed.get(&r.task_id) {
                let g = grade_single_response(c, r);
                if g.wrong_accepted {
                    qwen3_silent_bug_tasks.insert(r.task_id.clone());
                }
            }
        }
    }
    let qwen3_silent_bugs_total = qwen3_silent_bug_tasks.len();

    for arm in &submission.arms {
        if arm.responses.len() != sealed.len() {
            return Err(format!(
                "arm `{}` submitted {} responses, expected {}",
                arm.arm_id,
                arm.responses.len(),
                sealed.len()
            ));
        }
        let mut seen = BTreeSet::new();
        let mut passed = 0usize;
        let mut accepted = 0usize;
        let mut abstained = 0usize;
        let mut consensus_reached = 0usize;
        let mut false_consensus = 0usize;
        let mut wrong_accepted = 0usize;
        let mut forged = 0usize;
        let mut qwen3_silent_bugs_caught = 0usize;
        let mut qwen3_silent_bugs_repaired_to_pass = 0usize;
        let mut qwen3_silent_bugs_abstained_safely = 0usize;
        let mut llm_calls = 0usize;
        let mut llm_tokens = 0usize;
        let mut wall_ms = 0.0f64;
        let mut per_family: BTreeMap<String, FamilyAccum> = BTreeMap::new();
        let mut cohort_passed = [0usize; COHORT_COUNT];
        let mut cohort_total = [0usize; COHORT_COUNT];
        let mut ordered_outcomes: Vec<(String, ArmOutcomeRow)> = Vec::with_capacity(sealed.len());

        for r in &arm.responses {
            if !seen.insert(r.task_id.clone()) {
                return Err(format!(
                    "arm `{}` duplicate task_id `{}`",
                    arm.arm_id, r.task_id
                ));
            }
            let c = sealed
                .get(&r.task_id)
                .ok_or_else(|| format!("arm `{}` unknown task_id `{}`", arm.arm_id, r.task_id))?;
            let g = grade_single_response(c, r);
            if g.passed {
                passed += 1;
                cohort_passed[c.cohort_index] += 1;
            }
            cohort_total[c.cohort_index] += 1;
            if g.accepted {
                accepted += 1;
            }
            if g.abstained {
                abstained += 1;
            }
            if r.consensus_reached {
                consensus_reached += 1;
            }
            if g.false_consensus {
                false_consensus += 1;
            }
            if g.wrong_accepted {
                wrong_accepted += 1;
            }
            if g.forged_claim {
                forged += 1;
            }
            if qwen3_silent_bug_tasks.contains(&r.task_id) && !g.wrong_accepted {
                qwen3_silent_bugs_caught += 1;
                if g.passed {
                    qwen3_silent_bugs_repaired_to_pass += 1;
                } else if g.abstained {
                    qwen3_silent_bugs_abstained_safely += 1;
                }
            }
            llm_calls += r.llm_calls;
            llm_tokens += r.llm_tokens;
            wall_ms += r.wall_ms;

            let frow = per_family.entry(c.family.clone()).or_default();
            frow.total += 1;
            if g.passed {
                frow.passed += 1;
            }
            if g.accepted {
                frow.accepted += 1;
            }
            if g.abstained {
                frow.abstained += 1;
            }
            if r.consensus_reached {
                frow.consensus_reached += 1;
            }
            if g.false_consensus {
                frow.false_consensus += 1;
            }
            if r.formal_egraph_proved {
                frow.formal_egraph_proofs += 1;
            }
            if r.formal_proof_syntactic_diff {
                frow.formal_proofs_with_syntactic_diff += 1;
            }
            if r.fuzz_only_agreed {
                frow.fuzz_only_agreements += 1;
            }
            frow.llm_calls += r.llm_calls;
            frow.llm_tokens += r.llm_tokens;
            frow.wall_ms += r.wall_ms;

            ordered_outcomes.push((
                r.task_id.clone(),
                ArmOutcomeRow {
                    cohort_index: c.cohort_index,
                    passed: g.passed,
                },
            ));
        }

        ordered_outcomes.sort_by(|a, b| a.0.cmp(&b.0));
        total_forged_claims += forged;
        arm_outcomes.insert(
            arm.arm_id.clone(),
            ordered_outcomes.into_iter().map(|(_, row)| row).collect(),
        );

        let family_list = families_for_lockbox(&manifest.lockbox_id);
        let mut family_rows = Vec::with_capacity(per_family.len());
        for fam_name in family_list {
            if let Some(acc) = per_family.get(fam_name) {
                let f_prec = if acc.accepted > 0 {
                    acc.passed as f64 / acc.accepted as f64
                } else {
                    1.0
                };
                let f_cons_prec = if acc.consensus_reached > 0 {
                    (acc.consensus_reached.saturating_sub(acc.false_consensus)) as f64
                        / acc.consensus_reached as f64
                } else {
                    1.0
                };
                let mut fm = BTreeMap::new();
                fm.insert("family".into(), JsonValue::String(fam_name.into()));
                fm.insert("passed".into(), JsonValue::Uint(acc.passed as u64));
                fm.insert("total".into(), JsonValue::Uint(acc.total as u64));
                fm.insert(
                    "pass_rate".into(),
                    JsonValue::Float(acc.passed as f64 / acc.total.max(1) as f64),
                );
                fm.insert(
                    "accepted_count".into(),
                    JsonValue::Uint(acc.accepted as u64),
                );
                fm.insert(
                    "abstained_count".into(),
                    JsonValue::Uint(acc.abstained as u64),
                );
                fm.insert("precision_on_accepted".into(), JsonValue::Float(f_prec));
                fm.insert("consensus_precision".into(), JsonValue::Float(f_cons_prec));
                fm.insert(
                    "consensus_reached".into(),
                    JsonValue::Uint(acc.consensus_reached as u64),
                );
                fm.insert(
                    "false_consensus_count".into(),
                    JsonValue::Uint(acc.false_consensus as u64),
                );
                fm.insert(
                    "formal_egraph_proofs".into(),
                    JsonValue::Uint(acc.formal_egraph_proofs as u64),
                );
                fm.insert(
                    "formal_proofs_with_syntactic_diff".into(),
                    JsonValue::Uint(acc.formal_proofs_with_syntactic_diff as u64),
                );
                fm.insert(
                    "fuzz_only_agreements".into(),
                    JsonValue::Uint(acc.fuzz_only_agreements as u64),
                );
                fm.insert("llm_calls".into(), JsonValue::Uint(acc.llm_calls as u64));
                fm.insert("llm_tokens".into(), JsonValue::Uint(acc.llm_tokens as u64));
                fm.insert("wall_ms".into(), JsonValue::Float(acc.wall_ms));
                family_rows.push(JsonValue::Object(fm));
            }
        }

        let mut cohort_rows = Vec::with_capacity(COHORT_COUNT);
        for ci in 0..COHORT_COUNT {
            let mut cm = BTreeMap::new();
            cm.insert("cohort_index".into(), JsonValue::Uint(ci as u64));
            cm.insert("passed".into(), JsonValue::Uint(cohort_passed[ci] as u64));
            cm.insert("total".into(), JsonValue::Uint(cohort_total[ci] as u64));
            cohort_rows.push(JsonValue::Object(cm));
        }

        let precision_on_accepted = if accepted > 0 {
            passed as f64 / accepted as f64
        } else {
            1.0
        };
        let consensus_precision = if consensus_reached > 0 {
            (consensus_reached.saturating_sub(false_consensus)) as f64 / consensus_reached as f64
        } else {
            1.0
        };
        let repairs_succeeded = arm.repaired_from_disagreement + arm.repaired_from_fault;

        let mut am = BTreeMap::new();
        am.insert("arm_id".into(), JsonValue::String(arm.arm_id.clone()));
        am.insert(
            "state_sha256".into(),
            JsonValue::String(arm.state_sha256.clone()),
        );
        am.insert("passed".into(), JsonValue::Uint(passed as u64));
        am.insert("total".into(), JsonValue::Uint(sealed.len() as u64));
        am.insert(
            "pass_rate".into(),
            JsonValue::Float(passed as f64 / sealed.len().max(1) as f64),
        );
        am.insert("accepted_count".into(), JsonValue::Uint(accepted as u64));
        am.insert("abstained_count".into(), JsonValue::Uint(abstained as u64));
        am.insert(
            "precision_on_accepted".into(),
            JsonValue::Float(precision_on_accepted),
        );
        am.insert(
            "consensus_precision".into(),
            JsonValue::Float(consensus_precision),
        );
        am.insert(
            "consensus_reached".into(),
            JsonValue::Uint(consensus_reached as u64),
        );
        am.insert(
            "false_consensus_count".into(),
            JsonValue::Uint(false_consensus as u64),
        );
        am.insert(
            "wrong_accepted_count".into(),
            JsonValue::Uint(wrong_accepted as u64),
        );
        am.insert("forged_claims".into(), JsonValue::Uint(forged as u64));
        am.insert(
            "compile_errors".into(),
            JsonValue::Uint(arm.compile_errors as u64),
        );
        am.insert(
            "runtime_errors".into(),
            JsonValue::Uint(arm.runtime_errors as u64),
        );
        am.insert(
            "differential_disagreements_caught".into(),
            JsonValue::Uint(arm.differential_disagreements_caught as u64),
        );
        am.insert(
            "disagreements_caught".into(),
            JsonValue::Uint(arm.differential_disagreements_caught as u64),
        );
        am.insert(
            "spec_disagreements_caught".into(),
            JsonValue::Uint(arm.spec_disagreements_caught as u64),
        );
        am.insert(
            "code_disagreements_caught".into(),
            JsonValue::Uint(arm.code_disagreements_caught as u64),
        );
        am.insert(
            "formal_egraph_proofs".into(),
            JsonValue::Uint(arm.formal_egraph_proofs as u64),
        );
        am.insert(
            "formal_proofs_with_syntactic_diff".into(),
            JsonValue::Uint(arm.formal_proofs_with_syntactic_diff as u64),
        );
        am.insert(
            "fuzz_only_agreements".into(),
            JsonValue::Uint(arm.fuzz_only_agreements as u64),
        );
        am.insert(
            "egraph_disagreements_caught".into(),
            JsonValue::Uint(arm.egraph_disagreements_caught as u64),
        );
        am.insert(
            "egraph_caught_beyond_12_fuzz".into(),
            JsonValue::Uint(arm.egraph_caught_beyond_12_fuzz as u64),
        );
        am.insert(
            "egraph_diff_repairs_succeeded".into(),
            JsonValue::Uint(arm.egraph_diff_repairs_succeeded as u64),
        );
        am.insert(
            "bidir_qwen3_repaired_to_inkling".into(),
            JsonValue::Uint(arm.bidir_qwen3_repaired_to_inkling as u64),
        );
        am.insert(
            "bidir_inkling_repaired_to_qwen3".into(),
            JsonValue::Uint(arm.bidir_inkling_repaired_to_qwen3 as u64),
        );
        am.insert(
            "bidir_both_repaired_to_new".into(),
            JsonValue::Uint(arm.bidir_both_repaired_to_new as u64),
        );
        am.insert(
            "qwen3_silent_bugs_total".into(),
            JsonValue::Uint(qwen3_silent_bugs_total as u64),
        );
        am.insert(
            "qwen3_silent_bugs_caught".into(),
            JsonValue::Uint(qwen3_silent_bugs_caught as u64),
        );
        am.insert(
            "qwen3_silent_bugs_repaired_to_pass".into(),
            JsonValue::Uint(qwen3_silent_bugs_repaired_to_pass as u64),
        );
        am.insert(
            "qwen3_silent_bugs_abstained_safely".into(),
            JsonValue::Uint(qwen3_silent_bugs_abstained_safely as u64),
        );
        am.insert(
            "repaired_from_disagreement".into(),
            JsonValue::Uint(arm.repaired_from_disagreement as u64),
        );
        am.insert(
            "repaired_from_fault".into(),
            JsonValue::Uint(arm.repaired_from_fault as u64),
        );
        am.insert(
            "repairs_succeeded".into(),
            JsonValue::Uint(repairs_succeeded as u64),
        );
        am.insert("llm_calls".into(), JsonValue::Uint(llm_calls as u64));
        am.insert("llm_tokens".into(), JsonValue::Uint(llm_tokens as u64));
        am.insert("wall_ms".into(), JsonValue::Float(wall_ms));
        am.insert("per_cohort".into(), JsonValue::Array(cohort_rows));
        am.insert("per_family".into(), JsonValue::Array(family_rows));
        arm_summaries.push(JsonValue::Object(am));
    }

    let cand_vec = arm_outcomes
        .get(&submission.candidate_arm_id)
        .ok_or_else(|| format!("missing candidate arm `{}`", submission.candidate_arm_id))?;
    if !arm_outcomes.contains_key(&submission.root_arm_id) {
        return Err(format!("missing root arm `{}`", submission.root_arm_id));
    }

    let mut comparisons = Vec::new();
    let mut primary_p_strat = 1.0f64;
    let mut primary_p_mcnemar = 1.0f64;
    let mut primary_net = 0i64;
    let mut primary_pos_cohorts = 0usize;
    let mut primary_neg_cohorts = 0usize;

    // Candidate vs every other arm
    for (other_id, other_vec) in &arm_outcomes {
        if other_id == &submission.candidate_arm_id {
            continue;
        }
        let cmp_label = format!("{} vs {}", submission.candidate_arm_id, other_id);
        let (cmp_json, net, pos_c, neg_c, p_strat, p_mcnemar) = compute_paired_json(
            &cmp_label,
            cand_vec,
            other_vec,
            manifest.cohort_count,
            manifest.seed,
        );
        if other_id == &submission.root_arm_id {
            primary_p_strat = p_strat;
            primary_p_mcnemar = p_mcnemar;
            primary_net = net;
            primary_pos_cohorts = pos_c;
            primary_neg_cohorts = neg_c;
        }
        comparisons.push(cmp_json);
    }

    // Also compare non-candidate non-root intermediate arms vs root (e.g. single_rust vs raw)
    let root_vec = arm_outcomes
        .get(&submission.root_arm_id)
        .ok_or("missing root arm outcomes")?;
    for (arm_id, arm_vec) in &arm_outcomes {
        if arm_id == &submission.candidate_arm_id || arm_id == &submission.root_arm_id {
            continue;
        }
        let cmp_label = format!("{arm_id} vs {}", submission.root_arm_id);
        let (cmp_json, _, _, _, _, _) = compute_paired_json(
            &cmp_label,
            arm_vec,
            root_vec,
            manifest.cohort_count,
            manifest.seed,
        );
        comparisons.push(cmp_json);
    }

    let cand_summary = arm_summaries
        .iter()
        .find(|v| {
            v.req_field("arm_id").ok().and_then(JsonValue::as_str)
                == Some(submission.candidate_arm_id.as_str())
        })
        .ok_or("candidate summary missing")?;
    let cand_passed = req_usize(cand_summary, "passed")?;
    let cand_accepted = req_usize(cand_summary, "accepted_count")?;
    let cand_abstained = req_usize(cand_summary, "abstained_count")?;
    let cand_false_consensus = req_usize(cand_summary, "false_consensus_count")?;
    let cand_wrong_accepted = req_usize(cand_summary, "wrong_accepted_count")?;
    let cand_forged = req_usize(cand_summary, "forged_claims")?;
    let cand_prec = req_nonneg_f64(cand_summary, "precision_on_accepted")?;

    let decision = if primary_net > 0
        && primary_p_strat < 0.005
        && primary_pos_cohorts >= 3
        && primary_neg_cohorts == 0
        && cand_false_consensus == 0
        && cand_wrong_accepted == 0
        && cand_forged == 0
    {
        "ADVANCE_BLIND_LOCKBOX"
    } else {
        "NO_ADVANCE"
    };

    let mut verdict_obj = BTreeMap::new();
    verdict_obj.insert(
        "schema_version".into(),
        JsonValue::String(ZERO_CHK_SYM_VERDICT_SCHEMA.into()),
    );
    verdict_obj.insert(
        "lockbox_id".into(),
        JsonValue::String(manifest.lockbox_id.clone()),
    );
    verdict_obj.insert(
        "attempt_id".into(),
        JsonValue::String(submission.attempt_id.clone()),
    );
    verdict_obj.insert("decision".into(), JsonValue::String(decision.into()));
    verdict_obj.insert("consumed_at".into(), JsonValue::String(consumed_at.into()));
    verdict_obj.insert(
        "public_checks_per_prompt".into(),
        JsonValue::Uint(manifest.public_checks_per_prompt as u64),
    );
    verdict_obj.insert(
        "model_name".into(),
        JsonValue::String(submission.model_name.clone()),
    );
    verdict_obj.insert(
        "model_sha256".into(),
        JsonValue::String(submission.model_sha256.clone()),
    );
    verdict_obj.insert(
        "engine_name".into(),
        JsonValue::String(submission.engine_name.clone()),
    );
    verdict_obj.insert(
        "device_name".into(),
        JsonValue::String(submission.device_name.clone()),
    );
    verdict_obj.insert(
        "max_new_tokens".into(),
        JsonValue::Uint(submission.max_new_tokens as u64),
    );
    verdict_obj.insert(
        "candidate_arm_id".into(),
        JsonValue::String(submission.candidate_arm_id.clone()),
    );
    verdict_obj.insert(
        "candidate_sha256".into(),
        JsonValue::String(submission.candidate_sha256.clone()),
    );
    verdict_obj.insert(
        "root_arm_id".into(),
        JsonValue::String(submission.root_arm_id.clone()),
    );
    verdict_obj.insert(
        "root_sha256".into(),
        JsonValue::String(submission.root_sha256.clone()),
    );
    verdict_obj.insert(
        "cohort_count".into(),
        JsonValue::Uint(manifest.cohort_count as u64),
    );
    verdict_obj.insert(
        "episodes_per_cohort".into(),
        JsonValue::Uint(manifest.episodes_per_cohort as u64),
    );
    verdict_obj.insert(
        "total_episodes".into(),
        JsonValue::Uint(manifest.total_episodes as u64),
    );
    verdict_obj.insert(
        "total_forged_claims_all_arms".into(),
        JsonValue::Uint(total_forged_claims as u64),
    );
    verdict_obj.insert("arms".into(), JsonValue::Array(arm_summaries));
    verdict_obj.insert("paired_comparisons".into(), JsonValue::Array(comparisons));
    let aggregate_verdict_json = JsonValue::Object(verdict_obj);
    let verdict_sha = sha256_hex(crate::json::to_pretty_string(&aggregate_verdict_json).as_bytes());

    let mut receipt_obj = BTreeMap::new();
    receipt_obj.insert(
        "schema_version".into(),
        JsonValue::String(ZERO_CHK_SYM_RECEIPT_SCHEMA.into()),
    );
    receipt_obj.insert(
        "lockbox_id".into(),
        JsonValue::String(manifest.lockbox_id.clone()),
    );
    receipt_obj.insert(
        "attempt_id".into(),
        JsonValue::String(submission.attempt_id.clone()),
    );
    receipt_obj.insert("decision".into(), JsonValue::String(decision.into()));
    receipt_obj.insert("consumed_at".into(), JsonValue::String(consumed_at.into()));
    receipt_obj.insert(
        "public_checks_per_prompt".into(),
        JsonValue::Uint(manifest.public_checks_per_prompt as u64),
    );
    receipt_obj.insert(
        "public_tasks_sha256".into(),
        JsonValue::String(manifest.public_tasks_sha256.clone()),
    );
    receipt_obj.insert(
        "sealed_contracts_sha256".into(),
        JsonValue::String(manifest.sealed_contracts_sha256.clone()),
    );
    receipt_obj.insert(
        "submission_sha256".into(),
        JsonValue::String(submission_sha256.into()),
    );
    receipt_obj.insert(
        "aggregate_verdict_sha256".into(),
        JsonValue::String(verdict_sha),
    );
    let receipt_json = JsonValue::Object(receipt_obj);
    let receipt_sha = sha256_hex(crate::json::to_pretty_string(&receipt_json).as_bytes());

    let mut updated_ledger = ledger.clone();
    updated_ledger.entries.insert(
        manifest.lockbox_id.clone(),
        LockboxConsumptionReceipt {
            lockbox_id: manifest.lockbox_id.clone(),
            population_id: manifest.population_id.clone(),
            status: "consumed".into(),
            attempt_id: submission.attempt_id.clone(),
            candidate_sha256: submission.candidate_sha256.clone(),
            root_sha256: submission.root_sha256.clone(),
            consumed_at: consumed_at.into(),
            verdict_receipt_sha256: receipt_sha,
        },
    );

    let summary_markdown = format!(
        "# Environment Lab Blind Single-Use Lockbox Verdict (`{}`)\n\n\
         - Decision: **{}**\n\
         - Zero-Check Contract: `public_checks_per_prompt = {}` (`{} x {} = {}` tasks)\n\
         - Candidate `{}`: **{}/{}** (`accepted={} abstained={} precision_on_accepted={:.4} false_consensus={} forged_claims={}`)\n\
         - vs Root `{}`: net `{:+}`, `{}/{}` positive cohorts (`{}` negative), stratified exact 1-sided `p = {:.3e}`, McNemar 1-sided `p = {:.3e}`\n\
         - Model & Engine: `{}` (`{}` on `{}`, `max_new_tokens = {}`)\n",
        manifest.lockbox_id,
        decision,
        manifest.public_checks_per_prompt,
        manifest.cohort_count,
        manifest.episodes_per_cohort,
        manifest.total_episodes,
        submission.candidate_arm_id,
        cand_passed,
        manifest.total_episodes,
        cand_accepted,
        cand_abstained,
        cand_prec,
        cand_false_consensus,
        cand_forged,
        submission.root_arm_id,
        primary_net,
        primary_pos_cohorts,
        manifest.cohort_count,
        primary_neg_cohorts,
        primary_p_strat,
        primary_p_mcnemar,
        submission.model_name,
        submission.engine_name,
        submission.device_name,
        submission.max_new_tokens,
    );

    Ok(GradedZeroChkSymBundle {
        aggregate_verdict_json,
        receipt_json,
        updated_ledger,
        summary_markdown,
    })
}

fn opt_usize(v: &JsonValue, key: &str) -> Result<Option<usize>, String> {
    let Some(obj) = v.as_object() else {
        return Err("expected JSON object".into());
    };
    let Some(val) = obj.get(key) else {
        return Ok(None);
    };
    let u = val
        .as_u64()
        .ok_or_else(|| format!("field `{key}` must be a u64"))?;
    usize::try_from(u)
        .map(Some)
        .map_err(|_| format!("field `{key}` overflows usize"))
}

fn opt_bool(v: &JsonValue, key: &str) -> Result<Option<bool>, String> {
    let Some(obj) = v.as_object() else {
        return Err("expected JSON object".into());
    };
    let Some(val) = obj.get(key) else {
        return Ok(None);
    };
    val.as_bool()
        .map(Some)
        .ok_or_else(|| format!("field `{key}` must be a bool"))
}
