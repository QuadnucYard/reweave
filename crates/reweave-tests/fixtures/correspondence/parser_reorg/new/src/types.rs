enum Type {
    Tuple(Vec<Type>),
    Named(Name),
}

impl Cursor {
    fn parse_type(&mut self) -> Type {
        self.parse_type_expr()
    }
}
