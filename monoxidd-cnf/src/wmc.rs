use monoxidd::{Circuit, Var};

use crate::addmc::*;
use crate::cnf::*;


use oxidd::ManagerRef;
use oxidd::PseudoBooleanFunction;
use oxidd::VarNo;
use oxidd::mtbdd::terminal::F64;
use oxidd::mtbdd::{MTBDDManagerRef};
use oxidd::util::AllocResult;
use oxidd_core::Manager;
use oxidd::Function;
use oxidd_reorder::set_var_order;

use std::time::Instant;
use std::collections::BTreeMap;


/// Monolithic weighted model counting
/// This uses the brute-force oxidd function
pub fn mono_wmc<'id>(
	manager: &<Node as Function>::Manager<'id>,
    circuit: &Circuit,
    one: &Node,
    debug: bool
) -> AllocResult<F64> {

    let mut now = Instant::now();
	
    let f = formula(manager, circuit, one)?;

    if debug {
        println!("time elapsed calculating the clauses: {:.2?}", now.elapsed());
        println!("gc count after calculating the clauses: {}", manager.gc());
        println!("inner node count after calculating the clauses: {}", manager.num_inner_nodes());
    }
    else {
        manager.gc();
    }
    now = Instant::now();
	
    let weight = total_weight(manager, circuit, one)?;
    
    if debug {
        println!("time elapsed calculating the weights: {:.2?}", now.elapsed());
        println!("gc count after calculating the weights: {}", manager.gc());
        println!("inner node count after calculating the weights: {}", manager.num_inner_nodes());
    }
    else {
        manager.gc();
    }

    
    now = Instant::now();
    
    let res = f.wmc(&weight);
    if debug {
        println!("time elapsed calculating the wmc: {:.2?}", now.elapsed());
        println!("gc count after calculating the wmc: {}", manager.gc());
        println!("inner node count after calculating the wmc (should be the same as after the weights?): {}", manager.num_inner_nodes());
    } else {
        manager.gc();
    }
	
    Ok(res)
}

/// Returns a new Binary Tree that results of the element of lhs, except those that appear on rhs.
fn btree_substraction(lhs:&BTreeMap<usize,usize>, rhs:&BTreeMap<usize,usize>) -> BTreeMap<usize,usize> {
    let mut res:BTreeMap<usize, usize> = BTreeMap::new();
    for &k in lhs.keys() {
        if !rhs.contains_key(&k) {
            res.insert(k, lhs[&k]);
        }
    }
    res
}

pub fn addmc<'id>(
    manager: &<Node as Function>::Manager<'id>,
    circuit: &Circuit,
    one: &Node,
    pi: &[usize],
    rho : &Vec<usize>,
    clause_ranks : ClusterHeuristic,
    debug: bool
) -> AllocResult<F64> {
    let ranks = get_clause_ranks(circuit, rho, clause_ranks);
    let m = ranks.values().copied().max().unwrap_or(0) as usize;
    let mut all_vars: BTreeMap<usize,Var> = BTreeMap::new(); // set of all used variables
    let mut ks = Vec::new(); // vector of clusters of ADDs
    let mut xis = Vec::new(); // vector of used variables per cluster

    let mut now = Instant::now();

    for i in (1..=m).rev() {
        let gamm_i = get_all_clauses_with_rank(&ranks, i);
        let k_i = get_adds(manager, one, &gamm_i, circuit)?;

        let mut vars_i: BTreeMap<usize, Var> = BTreeMap::new();
        for &cl in &gamm_i {
            for x in circuit.get_vars_of_clause(cl).expect("clause index out of range") {
                vars_i.insert(pi.iter().position(|&y| x == y).expect("Variable not found on variable order"),x);
            }
        }

        let xi = btree_substraction(&vars_i, &all_vars);
        all_vars.extend(&vars_i);
        ks.push(k_i);
        xis.push(xi);
    }
    
    if debug {
        println!("time elapsed forming all ADDS: {:.2?}", now.elapsed());
        println!("gc count forming all ADDS: {}", manager.gc());
        println!("inner node count forming all ADDS: {}", manager.num_inner_nodes());
    }
    else {
        manager.gc(); // Still do the gc even without the debug config.
    }

    
    let mut result = None;

    for i in 1..=m {

        let k_i = ks.pop().unwrap();
        let xi = xis.pop().unwrap();

        if k_i.is_empty() {
            continue;
        }

        now = Instant::now();
        
        let mut ai = mult_adds(one, &k_i)?;
        // if debug {println!("gc count after multiplying all of cluster {}: {}", i, manager.gc());} else {manager.gc();}
        for (_, x) in xi {
            ai = mult_and_project(manager, one, x, circuit, &ai)?;
            if manager.num_inner_nodes() > 100000000 {
                if debug { 
                    println!("Capacity almost reached: {}. Libterated {}", manager.num_inner_nodes(), manager.gc());
                    println!("node count after projecting variable {}: {}", x, manager.num_inner_nodes());
                } else { manager.gc(); }
            }
        }
    
        if i < m {
            let j = choose_cluster(&ks, i, m);
            ks[m - j as usize].push(ai);
        } else {
            result = Some(ai.eval(std::iter::empty::<(VarNo, bool)>()));
        }

        if debug { // gc'ing after a cluster is overkill when 20% of variables force a gc.
            println!("time elapsed calculating cluster {}: {:.2?}", i, now.elapsed());
            // println!("gc count calculating cluster {}: {}", i, manager.gc());
            // println!("inner node count calculating cluster {}: {}", i, manager.num_inner_nodes());
        }
        else {
            // manager.gc();
        }

    }
    Ok(result.expect("the last cluster should not be empty"))
}


fn setup_manager(num_vars: usize) -> MTBDDManagerRef<F64> {
    let manager_ref: MTBDDManagerRef<F64> = oxidd::mtbdd::new_manager(190000000, 200000000, 512, 1);
    manager_ref.with_manager_exclusive(|manager| {
        manager.add_vars(u32::try_from(num_vars).expect("too many variables"));
    });
    manager_ref
}


#[derive(Debug, PartialEq)] //TODO: Remove?
pub enum WmcType {
    MonoWmc,
    AddMc
}


pub fn calculate_wmc(
    circuit: &Circuit,
    debug: bool, 
    wmc_type: &str,
    diagram_var_order: Heuristic,
    cluster_var_order: Heuristic,
    cluster_rank: ClusterHeuristic,
    _choose_cluster: &str) -> AllocResult<F64> {

    let wmctype = wmc_type.trim().to_lowercase();

	let manager_ref = setup_manager(circuit.num_inputs());

    match wmctype.as_str() {
           "mono" => manager_ref.with_manager_shared(|manager| -> AllocResult<F64> {
                                let one = Node::constant(manager, F64::from(1.0))?;
                                mono_wmc(manager, circuit, &one, debug)
                            }),
           "addmc" => {
                        let seed = 5412;
                        let pi = get_diagram_var_order(circuit, seed, diagram_var_order);

                        let rho = get_cluster_var_order(circuit, seed, cluster_var_order);

                        manager_ref.with_manager_exclusive(|manager| -> () {
                            let pi32 = pi.clone();
                            let pi32:Vec<u32> = pi32.iter().map(|&x| x as u32).collect();
                            set_var_order(manager,pi32.as_slice());
                        });

                        manager_ref.with_manager_shared(|manager| -> AllocResult<F64> {
                                    let one = Node::constant(manager, F64::from(1.0))?;
                                    addmc(manager, circuit, &one, &pi, &rho, cluster_rank, debug)
                                })
                    },
            &_ => unreachable!()
        }

}