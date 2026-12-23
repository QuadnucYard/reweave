impl Cursor {
    fn parse_stmt(&mut self) -> Stmt {
        Stmt::Block(self.parse_block())
    }

    fn parse_block(&mut self) -> Vec<Item> {
        self.parse_items()
    }
}
