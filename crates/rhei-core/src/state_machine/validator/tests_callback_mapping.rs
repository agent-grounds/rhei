    /// The machine of issue #855: `pending -> work` names its `on_leave` by `callback`
    /// and its `on_enter` inline, with `callbacks` written at the root as given.
    fn callback_mapping_machine(callback: &str, callbacks: &str) -> String {
        format!(
            "name: callback-mapping\nversion: 1\nstates:\n  pending:\n    initial: true\n    \
             description: Not started\n  work:\n    description: Working\n  done:\n    final: true\n    \
             description: Done\ntransitions:\n  - from: pending\n    to: work\n    \
             on_leave: {callback}\n    on_enter: \"cli:bash hooks/enter.sh\"\n  - from: work\n    \
             to: done\n{callbacks}"
        )
    }

    fn refusal(yaml: &str) -> String {
        StateMachine::from_yaml_str(yaml).expect_err("the machine is refused at load").to_string()
    }

    // §FS-rhei-transitions.4.7.1 §FS-rhei-validate.4
    #[test]
    fn a_logical_callback_name_with_no_cli_entry_is_refused_at_load_naming_the_edge() {
        for callbacks in [
            "",
            "callbacks:\n  nodejs:\n    prepare_activation: ./hooks/prepare.js:prepareActivation\n",
            "callbacks:\n  cli:\n    other: bash hooks/other.sh\n",
        ] {
            let message = refusal(&callback_mapping_machine("prepare_activation", callbacks));
            assert!(
                message.contains("the edge 'pending -> work' has on_leave 'prepare_activation'")
                    && message.contains("callbacks.cli"),
                "the refusal names the edge, the field, the value and the mapping; got: {message}"
            );
        }
    }

    // §FS-rhei-transitions.4.7.1 §FS-rhei-transitions.4.8
    #[test]
    fn a_logical_callback_name_resolves_to_its_cli_entry() {
        let machine = StateMachine::from_yaml_str(&callback_mapping_machine(
            "prepare_activation",
            "callbacks:\n  cli:\n    prepare_activation: bash hooks/prepare.sh\n    \
             cli:bash hooks/enter.sh: never looked up\n  nodejs:\n    \
             prepare_activation: ./hooks/prepare.js:prepareActivation\n",
        ))
        .expect("a mapped logical name loads");
        let rule = &machine.transitions[0];
        let on_leave = rule.on_leave.as_ref().expect("declared");
        assert_eq!(on_leave.0, "prepare_activation", "the rule keeps the name as declared");
        assert_eq!(machine.resolve_callback(on_leave).0, "cli:bash hooks/prepare.sh");
        let on_enter = rule.on_enter.as_ref().expect("declared");
        assert_eq!(
            machine.resolve_callback(on_enter),
            *on_enter,
            "a prefixed value is never looked up, even where the mapping has its text"
        );
        let callbacks = machine.callbacks.as_ref().expect("the mapping is loaded");
        assert_eq!(callbacks.nodejs["prepare_activation"], "./hooks/prepare.js:prepareActivation");
    }

    // §FS-rhei-transitions.4.7.1
    #[test]
    fn a_callback_on_a_platform_rhei_has_no_host_for_is_refused_at_load() {
        for value in ["js:startWork", "py:validate_dataset", "java:com.example.Handlers::run"] {
            let message = refusal(&callback_mapping_machine(&format!("\"{value}\""), ""));
            let prefix = value.split(':').next().expect("prefixed");
            assert!(
                message.contains(&format!("has on_leave '{value}'"))
                    && message.contains(&format!("no host for '{prefix}:'")),
                "the refusal names the value and its platform; got: {message}"
            );
        }
    }

    // §FS-rhei-transitions.4.8
    #[test]
    fn callbacks_of_another_shape_are_refused_at_load() {
        for (callbacks, expected) in [
            ("callbacks: 42\n", "callbacks"),
            ("callbacks:\n  ruby:\n    prepare_activation: x.rb\n", "ruby"),
            ("callbacks:\n  cli: bash hooks/prepare.sh\n", "callbacks"),
            ("callbacks:\n  cli:\n    prepare_activation: 42\n", "callbacks"),
            ("callbacks:\n  cli:\n    prepare_activation:\n", "callbacks"),
        ] {
            let message = refusal(&callback_mapping_machine("\"cli:true\"", callbacks));
            assert!(message.contains(expected), "expected '{expected}' in: {message}");
        }
    }

    // §FS-rhei-transitions.4.8
    #[test]
    fn a_cli_entry_that_is_not_a_command_is_refused_at_load() {
        for entry in [
            "./hooks/prepare.sh:prepare_activation",
            "handlers:prepare_activation",
            "com.example.Handlers::prepareActivation",
            "\"cli:bash hooks/prepare.sh\"",
            "\"js:prepareActivation\"",
            "\"  \"",
        ] {
            let callbacks = format!("callbacks:\n  cli:\n    prepare_activation: {entry}\n");
            let message = refusal(&callback_mapping_machine("prepare_activation", &callbacks));
            assert!(
                message.contains("'callbacks.cli.prepare_activation' is"),
                "the refusal names the entry; got: {message}"
            );
        }
        for command in ["bash ./hooks/prepare.sh prepare_activation", "C:\\hooks\\prepare.exe", "./prepare"] {
            let callbacks = format!("callbacks:\n  cli:\n    prepare_activation: '{command}'\n");
            StateMachine::from_yaml_str(&callback_mapping_machine("prepare_activation", &callbacks))
                .unwrap_or_else(|err| panic!("'{command}' is a command; got: {err}"));
        }
    }
