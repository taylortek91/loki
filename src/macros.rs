#[macro_export]
/// makes a list of widgets out of expressions, boxing and type erasing each.
macro_rules! children {
    ($($child:expr),* $(,)?) => {
        vec![
            $(
                Box::new($child) as Box<dyn $crate::Widget>
            ),*
        ]
    };
}

#[macro_export]
/// makes a list of shapes out of expressions, boxing and type erasing each.
macro_rules! shapes {
    ($($shape:expr),* $(,)?) => {
        vec![
            $(
                Box::new($shape) as Box<dyn $crate::Shape>
            ),*
        ]
    };
}

#[macro_export]
/// makes a list of d-bus arguments out of expressions.
macro_rules! arguments {
    ($($argument:expr),* $(,)?) => {
        vec![
            $(
                $crate::Argument::from($argument)
            ),*
        ]
    };
}
