use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq)]
pub enum Expression {
    Constant(f64),
    Variable(usize), // id of the variable (e.g. x or y would correspond to a usize)
    Add(Box<Expression>, Box<Expression>),
    Subtract(Box<Expression>, Box<Expression>),
    Multiply(Box<Expression>, Box<Expression>),
    //Divide(Box<Expression>, Box<Expression>),
    //Exponent(Box<Expression>, Box<Expression>),
}

impl Expression {
    pub fn solve(&self, variables: &HashMap<usize, f64>) -> Result<f64, String> {
        match &self {
            Self::Constant(val) => Ok(*val),
            Self::Variable(var_id) => {
                if let Some(val) = variables.get(var_id) {
                    Ok(*val)
                } else {
                    Err(format!("Variable {var_id} not resolved!").to_owned())
                }
            }
            Self::Add(left, right) => Ok(left.solve(variables)? + right.solve(variables)?),
            Self::Subtract(left, right) => Ok(left.solve(variables)? - right.solve(variables)?),
            Self::Multiply(left, right) => Ok(left.solve(variables)? * right.solve(variables)?),
        }
    }

    pub fn partial_derivative(&self, target: usize) -> Expression {
        match &self {
            Self::Constant(_) => Self::Constant(0f64),
            Self::Variable(var_id) => {
                if *var_id == target {
                    Self::Constant(1f64)
                } else {
                    Self::Constant(0f64)
                }
            }
            Self::Add(left, right) => Self::Add(
                Box::new(left.partial_derivative(target)),
                Box::new(right.partial_derivative(target)),
            ),
            Self::Subtract(left, right) => Self::Subtract(
                Box::new(left.partial_derivative(target)),
                Box::new(right.partial_derivative(target)),
            ),
            Self::Multiply(left, right) => Self::Add(
                Box::new(Self::Multiply(
                    Box::new(left.partial_derivative(target)),
                    right.clone(),
                )),
                Box::new(Self::Multiply(
                    left.clone(),
                    Box::new(right.partial_derivative(target)),
                )),
            ),
        }
    }
}

impl std::fmt::Display for Expression {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self {
            Self::Constant(val) => {
                write!(f, "{val}")
            }
            Self::Variable(var_id) => {
                write!(f, "x_{var_id}")
            }
            Self::Add(left, right) => {
                let left_formatted = format!("{left}");
                let right_formatted = format!("{right}");
                write!(f, "{left_formatted} + {right_formatted}")
            }
            Self::Subtract(left, right) => {
                let left_formatted = format!("{left}");
                let right_formatted = format!("{right}");
                write!(f, "{left_formatted} - {right_formatted}")
            }
            Self::Multiply(left, right) => {
                let left_formatted = format!("{left}");
                let right_formatted = format!("{right}");
                match **left {
                    Self::Add(_, _) | Self::Subtract(_, _) => {
                        write!(f, "({left_formatted})")?;
                    }
                    _ => {
                        write!(f, "{left_formatted}")?;
                    }
                }
                write!(f, " * ")?;
                match **right {
                    Self::Add(_, _) | Self::Subtract(_, _) => {
                        write!(f, "({right_formatted})")
                    }
                    _ => {
                        write!(f, "{right_formatted}")
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn x_squared_derivative() {
        let expr = Expression::Multiply(
            Box::new(Expression::Variable(0)),
            Box::new(Expression::Variable(0)),
        );
        println!("{expr}");
        println!("{}", expr.partial_derivative(0));
    }

    #[test]
    fn expression_format() {
        let expr = Expression::Add(
            Box::new(Expression::Multiply(
                Box::new(Expression::Subtract(
                    Box::new(Expression::Constant(4.)),
                    Box::new(Expression::Variable(0)),
                )),
                Box::new(Expression::Constant(4.)),
            )),
            Box::new(Expression::Variable(1)),
        );
        println!("{expr}");
        println!("{}", expr.partial_derivative(0));
    }

    #[test]
    fn solve() {
        let expr = Expression::Multiply(
            Box::new(Expression::Variable(0)),
            Box::new(Expression::Variable(0)),
        );
        assert_eq!(expr.solve(&HashMap::from([(0, 10.)])), Ok(100.));

        let expr = Expression::Add(
            Box::new(Expression::Multiply(
                Box::new(Expression::Subtract(
                    Box::new(Expression::Constant(4.)),
                    Box::new(Expression::Variable(0)),
                )),
                Box::new(Expression::Constant(4.)),
            )),
            Box::new(Expression::Variable(1)),
        );
        assert_eq!(expr.solve(&HashMap::from([(0, 2.), (1, 1.)])), Ok(9.));
        assert_eq!(expr.solve(&HashMap::from([(0, 2.), (1, 4.)])), Ok(12.));
    }
}
