/// Cursor state shared by all parsing operations.
pub struct Cursor {
    tokens: Vec<Token>,
}

impl Cursor {
    /// Parses an expression.
    fn parse_expr(&mut self) -> Expr {
        self.parse_primary()
    }
}
