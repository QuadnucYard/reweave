/// Parser state shared by all parsing operations.
pub struct Parser {
    tokens: Vec<Token>,
}

enum Type {
    Named(Name),
    Tuple(Vec<Type>),
}

impl Parser {
    /// Parses an expression.
    /// Guarantees forward progress.
    #[inline]
    fn parse_expr(&mut self) -> Expr {
        self.parse_primary()
    }

    fn parse_stmt(&mut self) -> Stmt {
        self.expect(LBrace);
        let body = self.parse_items();
        self.expect(RBrace);
        Stmt::Block(body)
    }

    fn parse_type(&mut self) -> Type {
        debug_assert!(self.has_tokens());
        self.parse_named_type()
    }

    fn recover(&mut self) {}
}
