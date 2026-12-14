use std::fmt::Display;
use clap::{Parser, ValueEnum};


#[derive(Debug, Clone, ValueEnum)]
pub enum VarHeuristic {
    Random,
    FromFile,
    Mcs,
    InvMcs
}


// Te pide el trait ToString, pero con display funcionta tambn
impl Display for VarHeuristic {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let _s = match self{
            Self::FromFile => "from-file",
            Self::Mcs => "mcs",
            Self::InvMcs => "inv-mcs",
            Self::Random => "random",
        };
        write!(f, "")
    }
}

#[derive(Debug, Clone, ValueEnum)]
pub enum ClHeuristic {
    Mono,
    Bucket,
    Bouquet,
}


// Te pide el trait ToString, pero con display funcionta tambn
impl Display for ClHeuristic {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let _s = match self{
            Self::Mono => "mono",
            Self::Bucket => "bucket",
            Self::Bouquet => "bouquet",
        };
        write!(f, "")
    }
}

#[derive(Parser, Debug, Clone)]
pub struct CnfCommand{
	/// Input file containing the cnf file.
    #[arg(short, long, required = true)]
    pub input: String,
    /// Type of Weighted Model Counting. Can only accept 'Mono' or 'ADDMC' [default: 'ADDMC']
    #[arg(long, default_value = "ADDMC")]
    pub wmc_type: String,
    /// Print debugging metrics.
    #[arg(long, default_value_t = false)]
    pub debug: bool,
    /// Heuristic for diagram var order
    #[arg(long, value_enum, default_value_t = VarHeuristic::Random)]
    pub diagram_var_order: VarHeuristic,
    /// Heuristic for cluster var order
    #[arg(long, value_enum, default_value_t = VarHeuristic::Random)]
    pub cluster_var_order: VarHeuristic,
    /// Heuristic for choosing the clause rank
    #[arg(long, value_enum, default_value_t = ClHeuristic::Mono)]
    pub cluster_rank: ClHeuristic,
    /// Heuristic for choosing the next cluster
    #[arg(long, default_value = "List")]
    pub choose_cluster: String,
}

#[derive(Parser, Debug, Clone)]
pub struct FTCommand{
	/// Input file containing the Fault Tree file.
    #[arg(short, long, required = true)]
    pub input: String,
    /// Compute TEP of the FT a given timepoint.
    #[arg(short, long, default_value_t = 1.0)]
    pub timepoint: f64,
    /// Where the cnf translation would reside.
    #[arg(short, long, default_value = "temp/temp")]
    pub cnf_file: String,
    /// Print debugging metrics.
    #[arg(long, default_value_t = false)]
    pub debug: bool,
    /// Type of Weighted Model Counting. Can only accept 'Mono' or 'ADDMC' [default: 'ADDMC']
    #[arg(long, default_value = "ADDMC")]
    pub wmc_type: String,
    /// Heuristic for diagram var order
    #[arg(long, value_enum, default_value_t = VarHeuristic::Random)]
    pub diagram_var_order: VarHeuristic,
    /// Heuristic for cluster var order
    #[arg(long, value_enum, default_value_t = VarHeuristic::Random)]
    pub cluster_var_order: VarHeuristic,
    /// Heuristic for clause rank
    #[arg(long, value_enum, default_value_t = ClHeuristic::Mono)]
    pub cluster_rank: ClHeuristic,
    /// Heuristic for choosing the next cluster
    #[arg(long, default_value = "List")]
    pub choose_cluster: String,
    /// If provided, the weights will be written to a separate file.
    #[arg(long)]
    pub w_file: Option<String>,
}