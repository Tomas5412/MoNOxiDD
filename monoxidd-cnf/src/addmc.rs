// Auxiliar functions related to the addmc algorithm.

use monoxidd::{Circuit, Var};
use crate::cnf::*;

use oxidd::PseudoBooleanFunction;
use oxidd::util::AllocResult;
use oxidd::Function;

use petgraph::graph::UnGraph;

use rand::rngs::StdRng;
use rand::seq::SliceRandom;
use rand::SeedableRng;
use std::collections::HashMap;


pub type VarOrder = Vec<Var>;

pub type ClauseOrder = HashMap<usize, usize>; // the value is the index in the clause vector of the circuit

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Heuristic{
    FromFile,
    Random,
    Mcs,
    InvMcs
}


/// A random permutation of 0..num_vars, mapping each variable to its position.
pub fn random_var_order(num_vars: usize, seed: u64) -> VarOrder {
    let mut vars: Vec<Var> = (0..num_vars).collect();
    vars.shuffle(&mut StdRng::seed_from_u64(seed));
    vars.into_iter()
        .collect()
}

fn mcs(circuit: &Circuit, invert:bool) -> VarOrder {
    let g = make_gaifman_graph(circuit);
    let n = circuit.num_inputs();
    let mut order:Vec<Var> = Vec::with_capacity(n);
    let mut vars:Vec<(Var,usize)> = Vec::with_capacity(n);
    for idx in g.node_indices() {
        let var = g[idx];          // Index<NodeIndex> returns the 'weight' (meaning the variable)
        let degree = g.neighbors(idx).count();
        vars.push((var as Var, degree));
    }
    vars.sort_by_key(|(_,a)| *a);
    if invert {vars.reverse();}
    for var in vars.iter() {
        order.push(var.0);
    }
    order
}

pub fn get_diagram_var_order(circuit: &Circuit, seed: u64, order:Heuristic) -> VarOrder {
    match order {
        Heuristic::Mcs => mcs(circuit, false),
        Heuristic::InvMcs => mcs(circuit, true),
        Heuristic::Random => random_var_order(circuit.num_inputs(), seed),
        Heuristic::FromFile => todo!(),
    }
    
}

pub fn get_cluster_var_order(circuit: &Circuit, seed: u64) -> VarOrder {
    // Different seed for independance
    random_var_order(circuit.num_inputs(), seed.wrapping_add(1))
}

/// For now every clause gets rank 1, so there is a single cluster.
pub fn get_clause_ranks(circuit: &Circuit, _rho: &VarOrder) -> ClauseOrder {
    (0..circuit.num_clauses()).map(|i| (i, 1)).collect()
}

/// All clause indices with the given rank, sorted so the result is deterministic.
pub fn get_all_clauses_with_rank(ranks: &ClauseOrder, rank: usize) -> Vec<usize> {
    let mut keys: Vec<usize> = ranks
        .iter()
        .filter(|&(_, &r)| r == rank)
        .map(|(&clause, _)| clause)
        .collect();
    keys.sort_unstable();
    keys
}

/// Create the ADDs from a number of clauses.
/// gamm is the slice of indeces of the clauses (that belong to circuit) to make.
pub fn get_adds<'id>(
    manager: &<Node as Function>::Manager<'id>,
    one: &Node,
    gamm: &[usize],
    circuit: &Circuit
) -> AllocResult<Vec<Node>> {
    gamm.iter()
        .map(|&cl| {
            let lits = circuit.get_clause(cl).expect("clause index out of range");
            clause(manager, one, lits)
        })
        .collect()
}

/// Multiply a vector of ADDs.
pub fn mult_adds(
    one: &Node,
    adds: &[Node],
    // adds: &[Node]
) -> AllocResult<Node> {
    let mut it = adds.iter();
    it.try_fold(one.clone(), |acc, a| acc.mul(a))
}

pub fn mult_and_project<'id>(
    manager: &<Node as Function>::Manager<'id>,
    one: &Node,
    x: Var,
    circuit: &Circuit,
    add: &Node
) -> AllocResult<Node> {
    let w = circuit.get_weight_of(x).expect("weights not found");
    let v = Node::var(manager, x as u32)?;
    let (neg_w, pos_w) = w.get_weights();
    let w_add = weighted_literal(manager, neg_w.unwrap_or(1.0), pos_w.unwrap_or(1.0), &v, one)?;
    add.mul(&w_add)?.project(&v)
}

pub fn choose_cluster(_ai:&Node, _i:usize)-> i64 { 1 }


pub fn make_gaifman_graph(circuit: &Circuit)-> UnGraph<Var, ()> {
    let n = circuit.num_inputs();
    let mut g = UnGraph::with_capacity(n, n * (n-1));
    
    // Since the "weights" are going to be the number of variables, first we need to add all the nodes
    let mut nodes = HashMap::with_capacity(n);
    for x in 0..n {
        let i = g.add_node(x);
        nodes.insert(x,i);
    }

    // Now we can go through the clauses
    let m = circuit.num_clauses();
    for i in 0..m {
        let vars:Vec<Var> = circuit.get_vars_of_clause(i).expect("Clause corrupted");
        let clause_size = vars.len();
        for j in 0..clause_size  {
            for k in (j + 1)..clause_size {
                g.update_edge(nodes[&vars[j]], nodes[&vars[k]], ());
            }
        }
    }
    g
}