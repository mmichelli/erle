//! The model itself, run by this program: nothing to install beside it.
//!
//! Its weights are kept in one byte each. Run as it comes, what passes between its layers is
//! squeezed into a byte too, and one loud channel drowns the rest. So the weights are opened up
//! when it is loaded and everything between them is run in full. Hex found that, and `unsqueeze`
//! follows how it does it.

use crate::Said;
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::Arc;
use tract_linalg::multithread::{multithread_tract_scope, Executor};
use tract_onnx::pb::{tensor_proto::DataType, GraphProto, NodeProto, TensorProto};
use tract_onnx::prelude::*;

const ASKED: [&str; 2] = ["input_ids", "attention_mask"];
const ANSWERS: [(&str, usize); 4] = [("action_logits", 15), ("left_punct_proj", 64), ("right_punct_proj", 64), ("case_logits", 4)];

pub struct Model {
    plan: Arc<TypedRunnableModel>,
    answers: Vec<usize>,
    hands: Executor,
}

impl Model {
    /// `squeezed` is how many weights are to be opened up. Another number is another model.
    pub fn open(file: &Path, squeezed: usize) -> Result<Model, String> {
        let why = |e: TractError| format!("{}: {e}", file.display());
        let onnx = tract_onnx::onnx().with_ignore_value_info(true).with_ignore_output_shapes(true);
        let mut proto = onnx.proto_model_for_path(file).map_err(why)?;
        let graph = proto.graph.as_mut().ok_or("the model is empty")?;
        if graph.input.iter().map(|i| &i.name[..]).ne(ASKED) {
            return Err("the model asks for something else".into());
        }
        let answers = ANSWERS
            .iter()
            .map(|(name, _)| graph.output.iter().position(|o| o.name == *name).ok_or_else(|| format!("the model does not answer {name}")))
            .collect::<Result<_, _>>()?;
        let opened = unsqueeze(graph);
        if opened != squeezed {
            return Err(format!("{opened} weights were opened up, and there are {squeezed}"));
        }
        let mut model = onnx.model_for_proto_model(&proto).map_err(why)?;
        let long = model.symbols.sym("seq_len");
        for slot in 0..ASKED.len() {
            model.set_input_fact(slot, InferenceFact::dt_shape(i64::datum_type(), tvec!(1.to_dim(), long.to_dim()))).map_err(why)?;
        }
        let plan = model.into_optimized().and_then(TypedModel::into_runnable).map_err(why)?;
        let hands = std::thread::available_parallelism().map_or(1, |n| n.get().min(4));
        Ok(Model { plan, answers, hands: Executor::multithread_with_name(hands, "tidy") })
    }

    /// What it says at each place in `first`.
    pub fn read(&self, ids: &[u32], first: &[usize]) -> Result<Vec<Said>, String> {
        let row = |of: Vec<i64>| tract_ndarray::Array2::from_shape_vec((1, ids.len()), of).map(|a| TValue::from(a.into_tensor())).map_err(|e| e.to_string());
        let asked = tvec![row(ids.iter().map(|&i| i64::from(i)).collect())?, row(vec![1; ids.len()])?];
        let out = multithread_tract_scope(self.hands.clone(), || self.plan.run(asked)).map_err(|e| e.to_string())?;
        let mut heads = Vec::new();
        for (&slot, (name, wide)) in self.answers.iter().zip(ANSWERS) {
            if out[slot].shape() != [1, ids.len(), wide] {
                return Err(format!("{name} is of another size"));
            }
            let all = out[slot].try_as_plain_ram().and_then(|p| p.as_slice::<f32>()).map_err(|e| e.to_string())?;
            if all.iter().any(|v| !v.is_finite()) {
                return Err(format!("{name} is not all numbers"));
            }
            heads.push(all);
        }
        let of = |head: usize, at: usize| heads[head][at * ANSWERS[head].1..(at + 1) * ANSWERS[head].1].to_vec();
        Ok(first.iter().map(|&at| Said { act: of(0, at), left: of(1, at), right: of(2, at), case: of(3, at) }).collect())
    }
}

/// Every `DynamicQuantizeLinear, MatMulInteger, Cast, Mul` into one `MatMul` with whole numbers.
/// How many there were.
fn unsqueeze(graph: &mut GraphProto) -> usize {
    let weights: HashMap<&str, &TensorProto> = graph.initializer.iter().map(|t| (&t.name[..], t)).collect();
    let from: HashMap<&str, &NodeProto> = graph.node.iter().flat_map(|n| n.output.iter().map(move |o| (&o[..], n))).collect();
    let mut plain = Vec::new();
    let mut opened: HashMap<String, TensorProto> = HashMap::new();
    for (at, node) in graph.node.iter().enumerate().filter(|(_, n)| n.op_type == "Mul" && n.input.len() == 2) {
        let either = [(0, 1), (1, 0)].iter().find_map(|&(a, b)| squeezed(&from, &weights, &node.input[a], &node.input[b]));
        let Some((input, weight)) = either else { continue };
        plain.push((at, NodeProto { input: vec![input, weight.name.clone()], output: node.output.clone(), name: node.name.clone(), op_type: "MatMul".into(), ..Default::default() }));
        opened.insert(weight.name.clone(), weight);
    }
    let count = plain.len();
    for (at, node) in plain {
        graph.node[at] = node;
    }
    graph.initializer.extend(opened.into_values());
    // What nothing asks for any more is let go of.
    let mut asked: HashSet<String> = graph.output.iter().map(|o| o.name.clone()).collect();
    for at in (0..graph.node.len()).rev() {
        if graph.node[at].output.iter().any(|o| asked.contains(o)) {
            asked.extend(graph.node[at].input.iter().cloned());
        } else {
            graph.node.remove(at);
        }
    }
    graph.initializer.retain(|t| asked.contains(&t.name));
    count
}

/// What goes into one squeezed multiplication, and its weight opened up.
fn squeezed(from: &HashMap<&str, &NodeProto>, weights: &HashMap<&str, &TensorProto>, answer: &str, scales: &str) -> Option<(String, TensorProto)> {
    let made = |by: &str, name: &str| from.get(name).copied().filter(|n| n.op_type == by);
    let times = made("MatMulInteger", made("Cast", answer)?.input.first()?)?;
    let squeeze = made("DynamicQuantizeLinear", times.input.first()?)?;
    let scale = made("Mul", scales)?.input.iter().find(|i| **i != squeeze.output[1])?;
    let (weight, scale) = (weights.get(&times.input.get(1)?[..])?, weights.get(&scale[..])?);
    let zero = times.input.get(3).and_then(|z| weights.get(&z[..]));
    let wide = usize::try_from(*weight.dims.get(1)?).ok()?;
    let (values, scale, zero) = (numbers(weight)?, numbers(scale)?, zero.map_or(Some(vec![0.0]), |z| numbers(z))?);
    let of = |list: &[f32], at: usize| list.get(if list.len() == 1 { 0 } else { at % wide }).copied();
    let raw_data = values.iter().enumerate().map(|(at, v)| Some(((v - of(&zero, at)?) * of(&scale, at)?).to_le_bytes())).collect::<Option<Vec<_>>>()?.concat();
    let name = format!("{} opened", weight.name);
    Some((squeeze.input[0].clone(), TensorProto { dims: weight.dims.clone(), data_type: DataType::Float as i32, name, raw_data, ..Default::default() }))
}

fn numbers(t: &TensorProto) -> Option<Vec<f32>> {
    let raw = &t.raw_data;
    Some(match DataType::try_from(t.data_type).ok()? {
        DataType::Float if raw.is_empty() => t.float_data.clone(),
        DataType::Float => raw.chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect(),
        DataType::Int8 | DataType::Uint8 if raw.is_empty() => t.int32_data.iter().map(|&v| v as f32).collect(),
        DataType::Int8 => raw.iter().map(|&b| f32::from(b as i8)).collect(),
        DataType::Uint8 => raw.iter().map(|&b| f32::from(b)).collect(),
        _ => return None,
    })
}
