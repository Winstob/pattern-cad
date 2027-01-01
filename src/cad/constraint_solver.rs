use super::expression::Expression;
use crate::cad::ElementId;
use levenberg_marquardt::*;
use nalgebra::{DMatrix, DVector, Dyn, Owned};
use std::collections::HashMap;

#[derive(Default)]
pub struct ConstraintSolver {
    subelement_var_id_map: HashMap<ElementId, HashMap<String, usize>>,
    variable_data: Vec<f64>,
}

#[derive(Default, Clone)]
struct ConstraintSolverProblem {
    equations: Vec<Expression>,
    parameters: DVector<f64>,
    variables: HashMap<usize, f64>, // only created internally
}

impl ConstraintSolver {
    pub fn new() -> Self {
        Self {
            subelement_var_id_map: HashMap::default(),
            variable_data: Vec::default(),
        }
    }

    pub fn add_variable(&mut self, element_id: ElementId, subelement: &str, value: f64) -> usize {
        let element_map = self
            .subelement_var_id_map
            .entry(element_id)
            .or_insert(HashMap::new());
        let var_id = self.variable_data.len();
        element_map.insert(subelement.to_owned(), var_id);
        self.variable_data.push(value);
        var_id
    }

    pub fn get_variable(&self, element_id: ElementId, subelement: &str) -> Result<usize, String> {
        match self.subelement_var_id_map.get(&element_id) {
            Some(element_map) => match element_map.get(subelement) {
                Some(var_id) => Ok(*var_id),
                None => Err(format!(
                    "Subelement \"{subelement}\" not found in element {element_id}!"
                )
                .to_owned()),
            },
            None => Err(format!("Element {element_id} not found in variables list!").to_owned()),
        }
    }

    pub fn get_variable_value(&self, var_id: usize) -> Result<f64, String> {
        match self.variable_data.get(var_id) {
            Some(&value) => Ok(value),
            None => Err("Variable {var_id} not found!".to_owned()),
        }
    }

    pub fn solve(&mut self, equations: Vec<Expression>) -> Result<(), String> {
        let mut problem = ConstraintSolverProblem {
            equations: equations,
            parameters: self.variable_data.clone().into(),
            variables: HashMap::default(),
        };
        problem.set_params(&self.variable_data.clone().into());
        let (result, report) = LevenbergMarquardt::new().minimize(problem);
        if !report.termination.was_successful()
            && report.termination != TerminationReason::NoResiduals
            && report.termination != TerminationReason::NoParameters
        {
            return Err(format!(
                "Could not solve constraints! Termination Reason: {:?}",
                report.termination
            )
            .to_owned());
        }
        self.variable_data = result.get_params();
        Ok(())
    }
}

impl ConstraintSolverProblem {
    pub fn get_params(&self) -> Vec<f64> {
        self.parameters.iter().copied().collect()
    }
}

impl LeastSquaresProblem<f64, Dyn, Dyn> for ConstraintSolverProblem {
    type ParameterStorage = Owned<f64, Dyn>;
    type ResidualStorage = Owned<f64, Dyn>;
    type JacobianStorage = Owned<f64, Dyn, Dyn>;

    fn set_params(&mut self, p: &DVector<f64>) {
        self.parameters.copy_from(p);

        // TODO: maybe this hashmap should stay a vec instead. is there any reason not to?
        self.variables = self.parameters.iter().copied().enumerate().collect();
    }

    fn params(&self) -> DVector<f64> {
        self.parameters.clone()
    }

    fn residuals(&self) -> Option<DVector<f64>> {
        let residuals: Result<Vec<f64>, String> = self
            .equations
            .iter()
            .map(|equation| equation.solve(&self.variables))
            .collect();
        if let Ok(residuals) = residuals {
            Some(DVector::from_vec(residuals))
        } else {
            println!("residuals: {residuals:?}");
            None
        }
    }

    fn jacobian(&self) -> Option<DMatrix<f64>> {
        let jacobian: Result<Vec<f64>, String> = self
            .equations
            .iter()
            .map(|equation| {
                (0..self.parameters.len())
                    .map(|idx| equation.partial_derivative(idx).solve(&self.variables))
            })
            .flatten()
            .collect();
        if let Ok(jacobian) = jacobian {
            Some(DMatrix::from_row_slice(
                self.equations.len(),
                self.variables.len(),
                &jacobian,
            ))
        } else {
            None
        }
    }
}
