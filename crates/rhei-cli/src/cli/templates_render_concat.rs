    /// Delegate operators to MiniJinja, then carry each string operand's own
    /// ranges into a derived allocation without changing its text or type.
    /// Keeping allocations alive prevents a later temporary reusing an identity.
    /// §FS-rhei-templates.5.3
    fn tracked_template_operation(
        left: minijinja::Value,
        right: minijinja::Value,
        operator: &str,
        tracking: &mut TemplateTextTracking,
    ) -> Result<minijinja::Value, minijinja::Error> {
        let mut native = MiniJinjaEnvironment::new();
        native.set_undefined_behavior(UndefinedBehavior::Strict);
        let expression = format!("left {operator} right");
        let result = native.compile_expression(&expression)?.eval(
            minijinja::context! { left => left.clone(), right => right.clone() },
        )?;
        let Some(text) = result.as_str() else { return Ok(result) };
        let mut placements = Vec::new();
        let mut append = |value: &minijinja::Value, offset: usize| {
            if let Some((_, spans)) = value.as_str()
                .and_then(|text| tracking.strings.get(&(text.as_ptr() as usize)))
            {
                placements.extend(spans.iter().map(|span| InputTextPlacement {
                    range: span.range.start + offset..span.range.end + offset,
                    origin: span.origin,
                }));
            }
        };
        if operator == "*" {
            let operand = if left.as_str().is_some() { &left } else { &right };
            let width = operand.as_str().map(str::len).unwrap_or(0);
            if width > 0 {
                for offset in (0..text.len()).step_by(width) {
                    append(operand, offset);
                }
            }
        } else {
            append(&left, 0);
            append(&right, left.to_string().len());
        }
        if placements.is_empty() { return Ok(result) }
        let text: std::sync::Arc<str> = text.into();
        let key = text.as_ptr() as usize;
        let value = minijinja::Value::from(text);
        tracking.strings.insert(key, (value.clone(), placements));
        Ok(value)
    }

    /// Instrument only parsed operators, never strings or raw template text.
    /// AST spans and lexer tokens retain grouping, precedence, whitespace and
    /// newlines. Internal filters cannot be shadowed by input/local variables.
    /// The authored source remains the source for diagnostic excerpts.
    /// §FS-rhei-templates.5 §FS-rhei-templates.5.3
    fn track_template_concats(raw: &str) -> String {
        use minijinja::machinery::{ast::*, parse, tokenize, Token};
        let Ok(ast) = parse(raw, "<template>", Default::default(), Default::default())
            else { return raw.to_owned() };
        let tokens: Vec<_> = tokenize(raw, false, Default::default(), Default::default())
            .filter_map(Result::ok).collect();
        #[derive(Default)]
        struct BoundaryEdits {
            closes: usize,
            opens: usize,
            operator: Option<String>,
        }
        let mut edits: BTreeMap<usize, BoundaryEdits> = BTreeMap::new();
        let mut visit = |expr: &Expr<'_>| {
            let Expr::BinOp(bin) = expr else { return };
            let (operator, filter) = match bin.op {
                BinOpKind::Concat => ('~', "__rhei_concat"),
                BinOpKind::Add => ('+', "__rhei_add"),
                BinOpKind::Mul => ('*', "__rhei_mul"),
                _ => return,
            };
            let Some((_, at)) = tokens.iter().find(|(token, span)| {
                span.start_offset >= bin.left.span().end_offset
                    && span.end_offset <= bin.right.span().start_offset
                    && matches!((operator, token),
                        ('~', Token::Tilde) | ('+', Token::Plus) | ('*', Token::Mul))
            }) else { return };
            edits.entry(bin.span().start_offset as usize).or_default().opens += 1;
            edits.entry(at.start_offset as usize).or_default().operator = Some(format!(")|{filter}("));
            edits.entry(bin.span().end_offset as usize).or_default().closes += 1;
        };
        visit_template_expressions(&ast, &mut visit);
        let mut result = String::new();
        let mut copied = 0;
        for (offset, changes) in edits {
            result.push_str(&raw[copied..offset]);
            copied = offset;
            // Close completed children before consuming a parent's adjacent operator.
            // Uniform wrappers nest by count, independent of AST visitation order.
            // §FS-rhei-templates.5 §FS-rhei-templates.5.3
            for _ in 0..changes.closes { result.push_str("))"); }
            for _ in 0..changes.opens { result.push_str("(("); }
            if let Some(replacement) = changes.operator {
                result.push_str(&replacement);
                copied += 1;
            }
        }
        result.push_str(&raw[copied..]);
        result
    }

    /// Traverse expressions in the supported statements with the engine's AST,
    /// so aliases, loop iterables and conditional branches share tracking.
    /// §FS-rhei-templates.5.3
    fn visit_template_expressions(
        statement: &minijinja::machinery::ast::Stmt<'_>,
        visit: &mut impl FnMut(&minijinja::machinery::ast::Expr<'_>),
    ) {
        use minijinja::machinery::ast::Stmt;
        let mut bodies: Vec<&[_]> = Vec::new();
        match statement {
            Stmt::Template(node) => bodies.push(&node.children),
            Stmt::EmitExpr(node) => visit_template_expression(&node.expr, visit),
            Stmt::ForLoop(node) => {
                visit_template_expression(&node.iter, visit);
                if let Some(expr) = &node.filter_expr { visit_template_expression(expr, visit); }
                bodies.extend([node.body.as_slice(), node.else_body.as_slice()]);
            }
            Stmt::IfCond(node) => {
                visit_template_expression(&node.expr, visit);
                bodies.extend([node.true_body.as_slice(), node.false_body.as_slice()]);
            }
            _ => {}
        }
        for body in bodies {
            for statement in body { visit_template_expressions(statement, visit); }
        }
    }

    /// Visit nested operands too, preserving individual sources in mixed-input
    /// concatenation rather than matching rendered text. §FS-rhei-templates.5.3
    fn visit_template_expression(
        expr: &minijinja::machinery::ast::Expr<'_>,
        visit: &mut impl FnMut(&minijinja::machinery::ast::Expr<'_>),
    ) {
        use minijinja::machinery::ast::{CallArg, Expr};
        visit(expr);
        let mut children = Vec::new();
        let mut arguments: &[_] = &[];
        match expr {
            Expr::BinOp(node) => children.extend([&node.left, &node.right]),
            Expr::UnaryOp(node) => children.push(&node.expr),
            Expr::IfExpr(node) => {
                children.extend([&node.test_expr, &node.true_expr]);
                children.extend(node.false_expr.as_ref());
            }
            Expr::Filter(node) => {
                children.extend(node.expr.as_ref());
                arguments = &node.args;
            }
            Expr::Test(node) => { children.push(&node.expr); arguments = &node.args; }
            Expr::Call(node) => { children.push(&node.expr); arguments = &node.args; }
            Expr::GetAttr(node) => children.push(&node.expr),
            Expr::GetItem(node) => children.extend([&node.expr, &node.subscript_expr]),
            Expr::List(node) => children.extend(&node.items),
            Expr::Map(node) => { children.extend(&node.keys); children.extend(&node.values); }
            Expr::Slice(node) => {
                children.push(&node.expr);
                children.extend(node.start.as_ref());
                children.extend(node.stop.as_ref());
                children.extend(node.step.as_ref());
            }
            _ => {}
        }
        for arg in arguments {
            let (CallArg::Pos(expr) | CallArg::Kwarg(_, expr)
                | CallArg::PosSplat(expr) | CallArg::KwargSplat(expr)) = arg;
            children.push(expr);
        }
        for child in children { visit_template_expression(child, visit); }
    }
