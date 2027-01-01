//! Multiplying with weights of four bits in whole numbers.
//!
//! The usual way opens the weights up to decimals first. Here the numbers from the layer before are made whole instead,
//! sixteen at a time with one step for each sixteen, and all of it is added up in sixteen bits. A processor does twice as
//! many of those at once, and nothing is opened up.

use tract_onnx::prelude::*;
use tract_onnx::tract_core::internal::*;

/// So many outputs are made at once.
const WIDE: usize = 16;
/// So many inputs have one step. The most a sum can be is 16 * 8 * 255, which sixteen bits just hold.
const RUN: usize = 16;
const MOST: f32 = 255.0;
/// So many rows are gone through at once, so that a weight is read once for all of them.
const ROWS: usize = 4;

/// The weights from every input to every output, with a scale for each output.
#[derive(Clone, PartialEq)]
pub(crate) struct Whole {
    inputs: usize,
    outputs: usize,
    /// For sixteen outputs at a time: a line for each input, with the first eight of them in the low halves.
    weights: Vec<[u8; WIDE / 2]>,
    scales: Vec<f32>,
}

impl Whole {
    /// `four` is the weight from an input to an output, 0 to 15, and 8 is nothing.
    pub(crate) fn new(inputs: usize, scales: &[f32], four: impl Fn(usize, usize) -> u8) -> Option<Whole> {
        let outputs = scales.len();
        let at = |input: usize, output: usize| if output < outputs { four(input, output) } else { 8 };
        let lines = (0..outputs).step_by(WIDE).flat_map(|first| (0..inputs).map(move |input| (first, input)));
        let weights = lines.map(|(first, input)| std::array::from_fn(|n| at(input, first + n) | at(input, first + n + WIDE / 2) << 4)).collect();
        inputs.is_multiple_of(RUN).then(|| Whole { inputs, outputs, weights, scales: scales.to_vec() })
    }

    /// Each row of `rows` multiplied with the weights.
    pub(crate) fn times(&self, rows: &[f32], out: &mut [f32]) {
        let (whole, steps) = made_whole(rows);
        let whole: Vec<&[i16]> = whole.chunks_exact(self.inputs).collect();
        let steps: Vec<&[f32]> = steps.chunks_exact(self.inputs / RUN).collect();
        for (n, weights) in self.weights.chunks_exact(self.inputs).enumerate() {
            let scales = &self.scales[n * WIDE..self.outputs.min((n + 1) * WIDE)];
            let mut put = |row: usize, sums: [[f32; WIDE / 2]; 2]| {
                let to = &mut out[row * self.outputs + n * WIDE..][..scales.len()];
                to.iter_mut().zip(sums.as_flattened()).zip(scales).for_each(|((to, sum), scale)| *to = sum * scale);
            };
            let (whole, last) = whole.as_chunks::<ROWS>();
            let (steps, last_steps) = steps.as_chunks::<ROWS>();
            let done = whole.len() * ROWS;
            for (at, (whole, steps)) in whole.iter().zip(steps).enumerate() {
                sums(weights, whole, steps).into_iter().enumerate().for_each(|(row, sums)| put(at * ROWS + row, sums));
            }
            for (at, (whole, steps)) in last.iter().zip(last_steps).enumerate() {
                let [one] = sums(weights, &[whole], &[steps]);
                put(done + at, one);
            }
        }
    }
}

/// The numbers as whole ones of at most 255 either way, and how much one of them is worth, for every sixteen.
fn made_whole(all: &[f32]) -> (Vec<i16>, Vec<f32>) {
    let mut whole = Vec::with_capacity(all.len());
    let steps = all.as_chunks::<RUN>().0.iter().map(|run| {
        let most = run.iter().fold(0f32, |most, x| most.max(x.abs()));
        let many = if most > 0.0 { MOST / most } else { 0.0 };
        whole.extend(run.map(|x| (x * many).round_ties_even() as i32 as i16));
        most / MOST
    }).collect();
    (whole, steps)
}

/// Sixteen outputs for each of the rows.
#[inline]
fn sums<const N: usize>(weights: &[[u8; WIDE / 2]], rows: &[&[i16]; N], steps: &[&[f32]; N]) -> [[[f32; WIDE / 2]; 2]; N] {
    let mut all = [[Sums::none(); 2]; N];
    let rows = rows.map(|row| row.as_chunks::<RUN>().0);
    for (at, weights) in weights.as_chunks::<RUN>().0.iter().enumerate() {
        let run = rows.map(|row| &row[at]);
        let mut sums = [[Eight::of(0); 2]; N];
        for (n, two) in weights.iter().enumerate() {
            let [low, high] = Eight::halves(two);
            for (sums, run) in sums.iter_mut().zip(run) {
                let x = Eight::of(run[n]);
                *sums = [sums[0].and(low, x), sums[1].and(high, x)];
            }
        }
        for ((all, sums), steps) in all.iter_mut().zip(sums).zip(steps) {
            sums[0].onto(&mut all[0], steps[at]);
            sums[1].onto(&mut all[1], steps[at]);
        }
    }
    all.map(|two| two.map(Sums::all))
}

/// A row of numbers, ready to be multiplied with many rows of weights that lie two in a byte, one after the other.
pub(crate) struct Ready {
    /// For eight bytes of weights: what the low halves are multiplied with, and the high ones.
    whole: Vec<[Eight; 2]>,
    /// One for each `LONG` of them.
    steps: Vec<f32>,
}

/// So many times two are added up in sixteen bits.
const LONG: usize = RUN / 2;

impl Ready {
    /// None if they do not come in sixteens.
    pub(crate) fn of(all: &[f32]) -> Option<Ready> {
        let (lines, []) = all.as_chunks::<16>() else { return None };
        let steps: Vec<f32> = lines.chunks(LONG).map(|run| run.as_flattened().iter().fold(0f32, |most, x| most.max(x.abs())) / MOST).collect();
        let whole = lines.iter().enumerate().map(|(at, line)| {
            let many = if steps[at / LONG] > 0.0 { 1.0 / steps[at / LONG] } else { 0.0 };
            let one = |n: usize| (line[n] * many).round_ties_even() as i16;
            [Eight::from(std::array::from_fn(|n| one(2 * n))), Eight::from(std::array::from_fn(|n| one(2 * n + 1)))]
        }).collect();
        Some(Ready { whole, steps })
    }

    /// This row times one of weights, whose scale is still to come.
    #[inline]
    pub(crate) fn times(&self, weights: &[u8]) -> f32 {
        let mut all = Sums::none();
        for ((whole, weights), step) in self.whole.chunks(LONG).zip(weights.as_chunks::<8>().0.chunks(LONG)).zip(&self.steps) {
            let mut sum = Eight::of(0);
            for ([even, odd], two) in whole.iter().zip(weights) {
                let [low, high] = Eight::halves(two);
                sum = sum.and(low, *even).and(high, *odd);
            }
            sum.onto(&mut all, *step);
        }
        all.all().iter().sum()
    }
}

/// Eight whole numbers of sixteen bits, side by side.
#[cfg(not(all(target_arch = "wasm32", target_feature = "simd128")))]
#[derive(Clone, Copy)]
struct Eight([i16; 8]);

#[cfg(not(all(target_arch = "wasm32", target_feature = "simd128")))]
impl Eight {
    fn of(one: i16) -> Eight {
        Eight([one; 8])
    }

    fn from(all: [i16; 8]) -> Eight {
        Eight(all)
    }

    /// The weights in the low halves, and those in the high ones.
    fn halves(two: &[u8; 8]) -> [Eight; 2] {
        [Eight(two.map(|two| i16::from(two & 15) - 8)), Eight(two.map(|two| i16::from(two >> 4) - 8))]
    }

    /// This, and `a` times `b`.
    fn and(self, a: Eight, b: Eight) -> Eight {
        Eight(std::array::from_fn(|n| self.0[n] + a.0[n] * b.0[n]))
    }

    /// Adds these to `all`, each worth `step`.
    fn onto(self, all: &mut Sums, step: f32) {
        all.0.iter_mut().zip(self.0).for_each(|(all, one)| *all += f32::from(one) * step);
    }
}

/// What eight of them add up to.
#[cfg(not(all(target_arch = "wasm32", target_feature = "simd128")))]
#[derive(Clone, Copy)]
struct Sums([f32; 8]);

#[cfg(not(all(target_arch = "wasm32", target_feature = "simd128")))]
impl Sums {
    fn none() -> Sums {
        Sums([0.0; 8])
    }

    fn all(self) -> [f32; 8] {
        self.0
    }
}

/// The same in a browser, where the compiler does not find these by itself.
#[cfg(all(target_arch = "wasm32", target_feature = "simd128"))]
#[derive(Clone, Copy)]
struct Eight(std::arch::wasm32::v128);

#[cfg(all(target_arch = "wasm32", target_feature = "simd128"))]
impl Eight {
    #[inline(always)]
    fn of(one: i16) -> Eight {
        Eight(std::arch::wasm32::i16x8_splat(one))
    }

    #[inline(always)]
    fn from([a, b, c, d, e, f, g, h]: [i16; 8]) -> Eight {
        Eight(std::arch::wasm32::i16x8(a, b, c, d, e, f, g, h))
    }

    #[inline(always)]
    fn halves(two: &[u8; 8]) -> [Eight; 2] {
        use std::arch::wasm32::*;
        let two = u16x8_extend_low_u8x16(u64x2_splat(u64::from_le_bytes(*two)));
        let eight = i16x8_splat(8);
        [Eight(i16x8_sub(v128_and(two, u16x8_splat(15)), eight)), Eight(i16x8_sub(u16x8_shr(two, 4), eight))]
    }

    #[inline(always)]
    fn and(self, a: Eight, b: Eight) -> Eight {
        use std::arch::wasm32::*;
        Eight(i16x8_add(self.0, i16x8_mul(a.0, b.0)))
    }

    #[inline(always)]
    fn onto(self, all: &mut Sums, step: f32) {
        use std::arch::wasm32::*;
        let more = |all, whole| f32x4_add(all, f32x4_mul(f32x4_convert_i32x4(whole), f32x4_splat(step)));
        all.0 = [more(all.0[0], i32x4_extend_low_i16x8(self.0)), more(all.0[1], i32x4_extend_high_i16x8(self.0))];
    }
}

/// What eight of them add up to.
#[cfg(all(target_arch = "wasm32", target_feature = "simd128"))]
#[derive(Clone, Copy)]
struct Sums([std::arch::wasm32::v128; 2]);

#[cfg(all(target_arch = "wasm32", target_feature = "simd128"))]
impl Sums {
    #[inline(always)]
    fn none() -> Sums {
        Sums([std::arch::wasm32::f32x4_splat(0.0); 2])
    }

    #[inline(always)]
    fn all(self) -> [f32; 8] {
        use std::arch::wasm32::f32x4_extract_lane as at;
        let [a, b] = self.0;
        [at::<0>(a), at::<1>(a), at::<2>(a), at::<3>(a), at::<0>(b), at::<1>(b), at::<2>(b), at::<3>(b)]
    }
}

/// The same as a step of the model.
#[derive(Clone, PartialEq)]
pub(crate) struct TimesWhole(pub(crate) Arc<Whole>);

impl Eq for TimesWhole {}

impl std::fmt::Debug for TimesWhole {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "TimesWhole({} to {})", self.0.inputs, self.0.outputs)
    }
}

impl Op for TimesWhole {
    fn name(&self) -> StaticName {
        "TimesWhole".into()
    }

    op_as_typed_op!();
}

impl EvalOp for TimesWhole {
    op_out_of_plan!();

    fn eval(&self, _: &EvalContext, inputs: TVec<TValue>) -> TractResult<TVec<TValue>> {
        let input = args_1!(inputs);
        let mut shape: TVec<usize> = input.shape().into();
        ensure!(shape.last() == Some(&self.0.inputs), "{:?} into {:?}", input.shape(), self);
        *shape.last_mut().context("a number alone")? = self.0.outputs;
        let mut out = vec![0f32; shape.iter().product()];
        self.0.times(input.try_as_plain_ram()?.as_slice::<f32>()?, &mut out);
        Ok(tvec!(tract_ndarray::ArrayD::from_shape_vec(&*shape, out)?.into_tvalue()))
    }
}

impl TypedOp for TimesWhole {
    as_op!();

    fn output_facts(&self, inputs: &[&TypedFact]) -> TractResult<TVec<TypedFact>> {
        let mut shape = inputs[0].shape.to_tvec();
        *shape.last_mut().context("a number alone")? = self.0.outputs.to_dim();
        Ok(tvec!(f32::fact(shape)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Numbers that look like anything, and are the same every time.
    fn some(many: usize) -> impl Iterator<Item = u32> {
        (0..many as u32).scan(7u32, |last, _| {
            *last = last.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            Some(*last >> 8)
        })
    }

    #[test]
    fn it_is_nearly_the_same_as_in_decimals() {
        let inputs = 64;
        for (rows, outputs) in [(1, 16), (4, 32), (7, 40), (9, 5)] {
            let fours: Vec<u8> = some(inputs * outputs).map(|n| (n % 16) as u8).collect();
            let scales: Vec<f32> = some(outputs).map(|n| 0.001 + (n % 100) as f32 / 1000.0).collect();
            let given: Vec<f32> = some(rows * inputs).map(|n| (n % 2001) as f32 / 1000.0 - 1.0).collect();
            let whole = Whole::new(inputs, &scales, |i, o| fours[i * outputs + o]).unwrap();
            let mut out = vec![0.0; rows * outputs];
            whole.times(&given, &mut out);
            for row in 0..rows {
                for o in 0..outputs {
                    let right: f32 = (0..inputs).map(|i| given[row * inputs + i] * (f32::from(fours[i * outputs + o]) - 8.0) * scales[o]).sum();
                    let off = (out[row * outputs + o] - right).abs() / scales[o];
                    assert!(off < 0.5, "{rows} rows, {outputs} outputs, at {row} {o}: {right} and not {}", out[row * outputs + o]);
                }
            }
        }
    }

    #[test]
    fn a_row_times_a_row_is_nearly_the_same_too() {
        for long in [16, 384, 400] {
            let given: Vec<f32> = some(long).map(|n| (n % 2001) as f32 / 1000.0 - 1.0).collect();
            let weights: Vec<u8> = some(long).skip(long / 2).map(|n| n as u8).collect();
            let right: f32 = (0..long).map(|n| given[n] * (f32::from(weights[n / 2] >> (n % 2 * 4) & 15) - 8.0)).sum();
            let sum = Ready::of(&given).unwrap().times(&weights);
            assert!((sum - right).abs() < 0.5, "{long}: {right} and not {sum}");
        }
        assert_eq!(Ready::of(&[-1.0; 128]).unwrap().times(&[0; 64]).round(), 1024.0);
        assert!(Ready::of(&[1.0; 20]).is_none());
    }

    #[test]
    fn the_biggest_numbers_fit() {
        let whole = Whole::new(16, &[1.0; 16], |_, _| 0).unwrap();
        let mut out = [0.0; 16];
        whole.times(&[1000.0; 16], &mut out);
        assert!(out.iter().all(|sum| (sum + 128_000.0).abs() < 1.0), "{out:?}");
    }

    #[test]
    fn inputs_that_do_not_come_in_sixteens_are_refused() {
        assert!(Whole::new(20, &[1.0], |_, _| 8).is_none());
    }
}
