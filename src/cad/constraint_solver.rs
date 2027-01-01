use super::expression::Expression;
use levenberg_marquardt::*;
use nalgebra::{DMatrix, DVector, Dyn, Owned};
use std::collections::HashMap;

#[derive(Default)]
pub struct ConstraintSolver {
    problem: ConstraintSolverProblem,
}

#[derive(Default, Clone)]
struct ConstraintSolverProblem {
    equations: Vec<Expression>,
    parameters: DVector<f64>,
    variables: HashMap<usize, f64>, // only created internally
}

impl ConstraintSolver {
    pub fn new(equations: Vec<Expression>, parameters: Vec<f64>) -> Self {
        let mut problem = ConstraintSolverProblem {
            equations: equations,
            parameters: DVector::<f64>::from_element(parameters.len(), 0.),
            variables: HashMap::default(),
        };
        problem.set_params(&parameters.into());
        Self { problem }
    }

    pub fn solve(&mut self) -> Result<Vec<f64>, String> {
        let (result, report) = LevenbergMarquardt::new().minimize(self.problem.clone());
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
        Ok(result.get_params())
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
