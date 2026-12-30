use std::collections::BTreeSet;
use yang5::context::{Context, ContextFlags};
use yang5::data::{
    Data, DataDiff, DataDiffFlags, DataFormat, DataImplicitFlags,
    DataOperation, DataParserFlags, DataPrinterFlags, DataTree,
    DataTreeOwningRef, DataValidationFlags,
};
use yang5::ffi;

static SEARCH_DIR: &str = "./assets/yang/";
static YANG_LIBRARY_FILE: &str = "./assets/data/lib.json";

static JSON_TREE1: &str = r###"
    {
        "ietf-interfaces:interfaces":{
            "interface": [
                {
                    "name": "eth/0/0",
                    "description": "ENG",
                    "type": "iana-if-type:ethernetCsmacd",
                    "enabled": true
                }
            ],
            "interface": [
                {
                    "name": "eth/0/1",
                    "description": "MKT",
                    "type": "iana-if-type:ethernetCsmacd",
                    "enabled": true
                }
            ]
        }
    }"###;
static JSON_TREE2: &str = r###"
    {
        "ietf-interfaces:interfaces":{
            "interface": [
                {
                    "name": "eth/0/0",
                    "description": "ENG",
                    "type": "iana-if-type:ethernetCsmacd",
                    "enabled": false
                }
            ],
            "interface": [
                {
                    "name": "eth/0/2",
                    "description": "MGMT",
                    "type": "iana-if-type:ethernetCsmacd",
                    "enabled": true
                }
            ]
        }
    }"###;
static JSON_TREE3: &str = r###"
    {
      "ietf-interfaces:interfaces": {
        "interface": [
          {
            "name": "eth0",
            "type": "iana-if-type:ethernetCsmacd",
            "if-index": 1,
            "admin-status": "up",
            "oper-status": "up",
            "statistics": {
              "discontinuity-time": "2014-07-29T13:43:12Z"
            }
          }
        ]
      }
    }"###;

static JSON_MERGE: &str = r###"
    {
        "ietf-interfaces:interfaces":{
            "interface": [
                {
                    "name": "eth/0/0",
                    "description": "ENG",
                    "type": "iana-if-type:ethernetCsmacd",
                    "enabled": false
                }
            ],
            "interface": [
                {
                    "name": "eth/0/1",
                    "description": "MKT",
                    "type": "iana-if-type:ethernetCsmacd",
                    "enabled": true
                }
            ],
            "interface": [
                {
                    "name": "eth/0/2",
                    "description": "MGMT",
                    "type": "iana-if-type:ethernetCsmacd",
                    "enabled": true
                }
            ]
        }
    }"###;
static JSON_DIFF: &str = r###"
    {
      "ietf-interfaces:interfaces": {
        "@": {
          "yang:operation": "none"
        },
        "interface": [
          {
            "name": "eth/0/0",
            "enabled": false,
            "@enabled": {
              "yang:operation": "replace",
              "yang:orig-default": false,
              "yang:orig-value": "true"
            }
          },      {
            "@": {
              "yang:operation": "delete"
            },
            "name": "eth/0/1",
            "description": "MKT",
            "type": "iana-if-type:ethernetCsmacd",
            "enabled": true
          },      {
            "@": {
              "yang:operation": "create"
            },
            "name": "eth/0/2",
            "description": "MGMT",
            "type": "iana-if-type:ethernetCsmacd",
            "enabled": true
          }
        ]
      }
    }"###;
static JSON_RDIFF: &str = r###"
    {
      "ietf-interfaces:interfaces": {
        "@": {
          "yang:operation": "none"
        },
        "interface": [
          {
            "name": "eth/0/0",
            "enabled": true,
            "@enabled": {
              "yang:operation": "replace",
              "yang:orig-default": false,
              "yang:orig-value": "false"
            }
          },
          {
            "@": {
              "yang:operation": "create"
            },
            "name": "eth/0/1",
            "description": "MKT",
            "@description": {
              "yang:operation": "create"
            },
            "type": "iana-if-type:ethernetCsmacd",
            "@type": {
              "yang:operation": "create"
            },
            "enabled": true,
            "@enabled": {
              "yang:operation": "create"
            }
          },
          {
            "@": {
              "yang:operation": "delete"
            },
            "name": "eth/0/2",
            "description": "MGMT",
            "@description": {
              "yang:operation": "delete"
            },
            "type": "iana-if-type:ethernetCsmacd",
            "@type": {
              "yang:operation": "delete"
            },
            "enabled": true,
            "@enabled": {
              "yang:operation": "delete"
            }
          }
        ]
      }
    }"###;
static JSON_NOTIF1: &str = r###"
    {
        "ietf-isis:attempt-to-exceed-max-sequence":{
          "routing-protocol-name":"main",
          "isis-level":"level-1",
          "lsp-id":"0000.0000.0000.00-00"
        }
    }"###;
static JSON_RPC1: &str = r###"
    {
        "ietf-isis:clear-adjacency":{
          "routing-protocol-instance-name":"main"
        }
    }"###;

static JSON_RPC2_OUTPUT: &str = r###"
    {
        "ietf-mpls-ldp:mpls-ldp-clear-peer":{
          "protocol-name":"test"
        }
    }"###;

static JSON_ACTION1: &str = r###"
    {
        "ietf-routing:routing": {
            "ribs": {
                "rib": [
                    {
                        "name": "default",
                        "active-route": {
                            "route": {
                                "source-protocol": "direct"
                            }
                        }
                    }
                ]
            }
        }
    }"###;

macro_rules! assert_data_eq {
    ($dnode1:expr, $dnode2:expr) => {
        let json1 = $dnode1
            .print_string(DataFormat::JSON, DataPrinterFlags::WITH_SIBLINGS)
            .expect("Failed to print data");
        let json2 = $dnode2
            .print_string(DataFormat::JSON, DataPrinterFlags::WITH_SIBLINGS)
            .expect("Failed to print data");

        assert_eq!(json1, json2);
    };
}

fn create_context() -> Context {
    // Initialize context.
    let mut ctx = Context::new(ContextFlags::NO_YANGLIBRARY)
        .expect("Failed to create context");
    ctx.set_searchdir(SEARCH_DIR)
        .expect("Failed to set YANG search directory");

    // Load YANG modules.
    for module_name in &[
        "iana-if-type",
        "ietf-interfaces",
        "ietf-ip",
        "ietf-routing",
        "ietf-isis",
        "ietf-mpls-ldp",
    ] {
        ctx.load_module(module_name, None, &[])
            .expect("Failed to load module");
    }

    ctx
}

fn create_yang_library_context() -> Context {
    // Initialize context.
    let ctx = Context::new_from_yang_library_file(
        YANG_LIBRARY_FILE,
        DataFormat::JSON,
        SEARCH_DIR,
        ContextFlags::empty(),
    )
    .expect("Failed to create yang library context");
    ctx
}

fn parse_json_data<'a>(ctx: &'a Context, string: &str) -> DataTree<'a> {
    DataTree::parse_string(
        &ctx,
        string,
        DataFormat::JSON,
        DataParserFlags::NO_VALIDATION,
        DataValidationFlags::empty(),
    )
    .expect("Failed to parse data tree")
}

fn parse_json_diff<'a>(ctx: &'a Context, string: &str) -> DataDiff<'a> {
    DataDiff::parse_string(
        &ctx,
        string,
        DataFormat::JSON,
        DataParserFlags::NO_VALIDATION,
        DataValidationFlags::empty(),
    )
    .expect("Failed to parse data diff")
}

fn parse_json_notification<'a>(ctx: &'a Context, string: &str) -> DataTree<'a> {
    DataTree::parse_op_string(
        &ctx,
        string,
        DataFormat::JSON,
        DataParserFlags::empty(),
        DataOperation::NotificationYang,
    )
    .expect("Failed to parse YANG RPC")
}

fn parse_json_rpc<'a>(ctx: &'a Context, string: &str) -> DataTree<'a> {
    DataTree::parse_op_string(
        &ctx,
        string,
        DataFormat::JSON,
        DataParserFlags::empty(),
        DataOperation::RpcYang,
    )
    .expect("Failed to parse YANG RPC")
}

fn parse_json_rpc_reply<'a>(ctx: &'a Context, string: &str) -> DataTree<'a> {
    DataTree::parse_op_string(
        &ctx,
        string,
        DataFormat::JSON,
        DataParserFlags::empty(),
        DataOperation::ReplyYang,
    )
    .expect("Failed to parse YANG RPC")
}

#[test]
fn data_find_xpath() {
    let ctx = create_context();
    let dtree1 = parse_json_data(&ctx, JSON_TREE1);

    assert_eq!(
        dtree1
            .find_xpath("/ietf-interfaces:interfaces/interface")
            .expect("Failed to lookup data")
            .map(|dnode| dnode.path())
            .collect::<Vec<String>>(),
        vec![
            "/ietf-interfaces:interfaces/interface[name='eth/0/0']",
            "/ietf-interfaces:interfaces/interface[name='eth/0/1']"
        ]
    );

    assert_eq!(
        dtree1
            .find_xpath(
                "/ietf-interfaces:interfaces/interface[name='eth/0/0']/*"
            )
            .expect("Failed to lookup data")
            .map(|dnode| dnode.path())
            .collect::<Vec<String>>(),
        vec![
            "/ietf-interfaces:interfaces/interface[name='eth/0/0']/name",
            "/ietf-interfaces:interfaces/interface[name='eth/0/0']/description",
            "/ietf-interfaces:interfaces/interface[name='eth/0/0']/type",
            "/ietf-interfaces:interfaces/interface[name='eth/0/0']/enabled",
        ]
    );
}

#[test]
fn data_find_path() {
    let ctx = create_context();
    let dtree1 = parse_json_data(&ctx, JSON_TREE1);

    assert!(dtree1
        .find_path("/ietf-interfaces:interfaces/interface")
        .is_err());
    assert!(dtree1
        .find_path("/ietf-interfaces:interfaces/interface[name='eth/0/0']")
        .is_ok());
}

#[test]
fn data_find_action_output_path() {
    let ctx = create_context();
    let dtree1 = parse_json_rpc_reply(&ctx, JSON_ACTION1);
    let dtree2 = parse_json_rpc_reply(&ctx, JSON_RPC2_OUTPUT);

    assert!(dtree1
        .find_output_path(
            "/ietf-routing:routing/ribs/rib[name='default']/active-route"
        )
        .is_ok());
    assert!(dtree2
        .find_output_path("/ietf-mpls-ldp:mpls-ldp-clear-peer/protocol-name")
        .is_ok());
}

#[test]
fn data_find_empty_tree() {
    let ctx = create_context();
    let dtree = DataTree::new(&ctx);

    assert_eq!(
        dtree
            .find_xpath("/ietf-interfaces:interfaces/interface")
            .expect("Failed to lookup data")
            .count(),
        0
    );
    assert_eq!(
        dtree
            .find_path("/ietf-interfaces:interfaces")
            .map(|_| ())
            .unwrap_err()
            .errcode,
        ffi::LY_ERR::LY_ENOTFOUND
    );
    assert_eq!(
        dtree
            .find_output_path(
                "/ietf-routing:routing/ribs/rib[name='default']/active-route"
            )
            .map(|_| ())
            .unwrap_err()
            .errcode,
        ffi::LY_ERR::LY_ENOTFOUND
    );
}

#[test]
fn data_edit() {
    let ctx = create_context();
    let mut dtree1 = parse_json_data(&ctx, JSON_TREE1);
    let dtree2 = parse_json_data(&ctx, JSON_TREE2);

    enum Operation {
        MODIFY(&'static str, Option<&'static str>),
        DELETE(&'static str),
    }

    let changes = [
        Operation::MODIFY(
            "/ietf-interfaces:interfaces/interface[name='eth/0/0']/enabled",
            Some("false"),
        ),
        Operation::DELETE(
            "/ietf-interfaces:interfaces/interface[name='eth/0/1']",
        ),
        Operation::MODIFY(
            "/ietf-interfaces:interfaces/interface[name='eth/0/2']/description",
            Some("MGMT"),
        ),
        Operation::MODIFY(
            "/ietf-interfaces:interfaces/interface[name='eth/0/2']/type",
            Some("iana-if-type:ethernetCsmacd"),
        ),
        Operation::MODIFY(
            "/ietf-interfaces:interfaces/interface[name='eth/0/2']/enabled",
            Some("true"),
        ),
    ];
    for change in &changes {
        match change {
            Operation::MODIFY(xpath, value) => {
                dtree1
                    .new_path(xpath, *value, false)
                    .expect("Failed to edit data tree");
            }
            Operation::DELETE(xpath) => {
                dtree1.remove(xpath).expect("Failed to edit data tree")
            }
        };
    }

    assert_data_eq!(&dtree1, &dtree2);
}

#[test]
fn data_validate() {
    let ctx = create_context();
    let mut dtree1 = parse_json_data(&ctx, JSON_TREE1);

    // Mandatory node "oper-status" instance does not exist.
    // (path: /ietf-interfaces:interfaces/interface/oper-status)
    assert!(dtree1.validate(DataValidationFlags::PRESENT).is_err());
}

#[test]
fn data_nul_character() {
    let ctx = create_context();
    let mut dtree1 = parse_json_data(&ctx, JSON_TREE1);

    let error = DataTree::parse_string(
        &ctx,
        "{}\0",
        DataFormat::JSON,
        DataParserFlags::NO_VALIDATION,
        DataValidationFlags::empty(),
    )
    .unwrap_err();
    assert_eq!(
        error.msg.as_deref(),
        Some("Invalid NUL character in input.")
    );
    assert!(dtree1
        .find_path("/ietf-interfaces:interfaces/interface[name='eth/0/0']\0")
        .is_err());
    assert!(dtree1
        .new_path(
            "/ietf-interfaces:interfaces/interface[name='eth/0/0']/description",
            Some("a\0b"),
            false,
        )
        .is_err());
}

#[test]
fn data_parse_subtree() {
    let ctx = create_test_context();
    for (format, data) in [
        (DataFormat::JSON, r#"{"counter": 5}"#),
        (
            DataFormat::XML,
            r#"<counter xmlns="urn:yang-rs:test">5</counter>"#,
        ),
    ] {
        let dtree = DataTree::parse_subtree(
            &ctx,
            Some("/yang-rs-test:types"),
            data,
            format,
            DataParserFlags::STRICT,
        )
        .expect("Failed to parse subtree");
        assert_eq!(
            dtree
                .find_path("/yang-rs-test:types/counter")
                .unwrap()
                .value_canonical()
                .as_deref(),
            Some("5")
        );
        // Parsing does not add the default timeout.
        assert!(dtree.find_path("/yang-rs-test:types/timeout").is_err());
    }
    for (format, data) in [
        (DataFormat::JSON, r#"{"yang-rs-test:types":{"counter":5}}"#),
        (
            DataFormat::XML,
            r#"<types xmlns="urn:yang-rs:test"><counter>5</counter></types>"#,
        ),
    ] {
        let dtree = DataTree::parse_subtree(
            &ctx,
            None,
            data,
            format,
            DataParserFlags::STRICT,
        )
        .expect("Failed to parse top-level nodes");
        assert!(dtree.find_path("/yang-rs-test:types/counter").is_ok());
    }
}

#[test]
fn data_parse_subtree_addressed_keys() {
    let ctx = create_context();
    for (path, keys, bodies) in [
        (
            "/ietf-interfaces:interfaces/interface[name='eth0']",
            1,
            vec![
                (DataFormat::JSON, r#"{"description":"test"}"#),
                (DataFormat::JSON, r#"{"name":"eth0","description":"test"}"#),
                (DataFormat::JSON, r#"{"name":"eth0","name":"eth0","description":"test"}"#),
                (DataFormat::XML, r#"<description xmlns="urn:ietf:params:xml:ns:yang:ietf-interfaces">test</description>"#),
                (DataFormat::XML, r#"<name xmlns="urn:ietf:params:xml:ns:yang:ietf-interfaces">eth0</name><description xmlns="urn:ietf:params:xml:ns:yang:ietf-interfaces">test</description>"#),
            ],
        ),
        (
            "/ietf-routing:routing/control-plane-protocols/control-plane-protocol[type='ietf-routing:direct'][name='main']",
            2,
            vec![
                (DataFormat::JSON, r#"{"description":"test"}"#),
                (DataFormat::JSON, r#"{"type":"ietf-routing:direct","name":"main","description":"test"}"#),
                (DataFormat::JSON, r#"{"name":"main","description":"test"}"#),
                (DataFormat::XML, r#"<description xmlns="urn:ietf:params:xml:ns:yang:ietf-routing">test</description>"#),
                (DataFormat::XML, r#"<type xmlns="urn:ietf:params:xml:ns:yang:ietf-routing" xmlns:rt="urn:ietf:params:xml:ns:yang:ietf-routing">rt:direct</type><name xmlns="urn:ietf:params:xml:ns:yang:ietf-routing">main</name><description xmlns="urn:ietf:params:xml:ns:yang:ietf-routing">test</description>"#),
            ],
        ),
    ] {
        for (format, body) in bodies {
            let parser_options = if matches!(format, DataFormat::JSON) {
                DataParserFlags::STRICT
            } else {
                DataParserFlags::empty()
            };
            let dtree = DataTree::parse_subtree(
                &ctx,
                Some(path),
                body,
                format,
                parser_options,
            )
            .expect("Failed to parse list children");
            let dnode = dtree.find_path(path).unwrap();
            assert_eq!(dnode.list_keys().count(), keys);
            assert_eq!(dnode.children().count(), keys + 1);
            assert_eq!(
                dtree.find_path(&format!("{}/description", path))
                    .unwrap()
                    .value_canonical()
                    .as_deref(),
                Some("test")
            );
        }
    }
}

#[test]
fn data_parse_subtree_errors() {
    let ctx = create_context();
    let interface = "/ietf-interfaces:interfaces/interface[name='eth0']";
    let protocol = "/ietf-routing:routing/control-plane-protocols/control-plane-protocol[type='ietf-routing:direct'][name='main']";
    for (path, format, data) in [
        (Some(interface), DataFormat::JSON, r#"{"name":"eth1"}"#),
        (Some(interface), DataFormat::JSON, r#"{"name":"eth0","name":"eth1"}"#),
        (Some(interface), DataFormat::XML, r#"<name xmlns="urn:ietf:params:xml:ns:yang:ietf-interfaces">eth1</name>"#),
        (Some(protocol), DataFormat::JSON, r#"{"name":"other"}"#),
        (Some(protocol), DataFormat::JSON, r#"{"type":"ietf-routing:static"}"#),
        (Some(protocol), DataFormat::XML, r#"<name xmlns="urn:ietf:params:xml:ns:yang:ietf-routing">other</name>"#),
        (Some(protocol), DataFormat::XML, r#"<type xmlns="urn:ietf:params:xml:ns:yang:ietf-routing" xmlns:rt="urn:ietf:params:xml:ns:yang:ietf-routing">rt:static</type>"#),
        (Some("/ietf-routing:routing/control-plane-protocols/control-plane-protocol[type='ietf-routing:direct']"), DataFormat::JSON, "{}"),
        (Some("/ietf-interfaces:interfaces/interface[name='eth0']/enabled"), DataFormat::JSON, "{}"),
        (Some(interface), DataFormat::JSON, r#"{"enabled":"invalid"}"#),
        (Some(interface), DataFormat::JSON, "{"),
        (Some(interface), DataFormat::XML, "<"),
        (Some(interface), DataFormat::JSON, "{}\0"),
        (Some(interface), DataFormat::XML, "\0"),
        (None, DataFormat::JSON, "{}\0"),
    ] {
        assert!(DataTree::parse_subtree(
            &ctx,
            path,
            data,
            format,
            DataParserFlags::empty(),
        )
        .is_err(), "Accepted invalid data: {:?}", data);
    }
}

#[test]
fn data_parse_subtree_lyb_rejected() {
    let ctx = create_context();
    for path in [None, Some("/ietf-interfaces:interfaces"), Some("invalid")] {
        for data in [b"".as_slice(), b"lyb"] {
            let error = DataTree::parse_subtree(
                &ctx,
                path,
                data,
                DataFormat::LYB,
                DataParserFlags::empty(),
            )
            .expect_err("Accepted LYB subtree input");
            assert_eq!(
                error.msg.as_deref(),
                Some("Subtree parsing supports JSON and XML only.")
            );
        }
    }
}

#[test]
fn data_parse_subtree_strict() {
    let ctx = create_test_context();
    for (path, data) in [
        (Some("/yang-rs-test:types"), r#"{"unknown":5}"#),
        (None, r#"{"yang-rs-test:unknown":{}}"#),
    ] {
        assert!(DataTree::parse_subtree(
            &ctx,
            path,
            data,
            DataFormat::JSON,
            DataParserFlags::STRICT,
        )
        .is_err());
    }
}

#[test]
fn data_duplicate_tree() {
    let ctx = create_context();
    let dtree1 = parse_json_data(&ctx, JSON_TREE1);
    let dup = dtree1.duplicate().expect("Failed to duplicate data tree");

    assert_data_eq!(&dtree1, &dup);
}

#[test]
fn data_duplicate_subtree() {
    let ctx = create_context();
    let dtree1 = parse_json_data(&ctx, JSON_TREE1);

    let dnode = dtree1
        .find_path("/ietf-interfaces:interfaces/interface[name='eth/0/0']")
        .expect("Failed to lookup data");

    // Duplicate without parents.
    let dup = dnode
        .duplicate(false)
        .expect("Failed to duplicate data subtree");
    assert_eq!(
        dup.traverse()
            .map(|dnode| dnode.path())
            .collect::<Vec<String>>(),
        vec![
            "/ietf-interfaces:interface[name='eth/0/0']",
            "/ietf-interfaces:interface[name='eth/0/0']/name",
            "/ietf-interfaces:interface[name='eth/0/0']/description",
            "/ietf-interfaces:interface[name='eth/0/0']/type",
            "/ietf-interfaces:interface[name='eth/0/0']/enabled",
        ]
    );

    // Duplicate with parents.
    let dup = dnode
        .duplicate(true)
        .expect("Failed to duplicate data subtree");
    assert_eq!(
        dup.traverse()
            .map(|dnode| dnode.path())
            .collect::<Vec<String>>(),
        vec![
            "/ietf-interfaces:interfaces",
            "/ietf-interfaces:interfaces/interface[name='eth/0/0']",
            "/ietf-interfaces:interfaces/interface[name='eth/0/0']/name",
            "/ietf-interfaces:interfaces/interface[name='eth/0/0']/description",
            "/ietf-interfaces:interfaces/interface[name='eth/0/0']/type",
            "/ietf-interfaces:interfaces/interface[name='eth/0/0']/enabled",
        ]
    );
}

#[test]
fn data_merge() {
    let ctx = create_context();
    let mut dtree1 = parse_json_data(&ctx, JSON_TREE1);
    let dtree2 = parse_json_data(&ctx, JSON_TREE2);
    let dtree_merge = parse_json_data(&ctx, JSON_MERGE);

    dtree1.merge(&dtree2).expect("Failed to merge data trees");
    assert_data_eq!(&dtree1, &dtree_merge);
}

#[test]
fn data_add_implicit() {
    let ctx = create_context();

    // Original data tree.
    let xpath = "/ietf-routing:routing/control-plane-protocols/control-plane-protocol[type='ietf-isis:isis'][name='main']/ietf-isis:isis/area-address";
    let mut dtree1 = DataTree::new(&ctx);
    dtree1
        .new_path(xpath, Some("00"), false)
        .expect("Failed to edit data tree");

    // Original data tree with implicit configuration nodes added.
    let mut dtree2 = dtree1.duplicate().expect("Failed to duplicate data");
    dtree2
        .add_implicit(DataImplicitFlags::NO_STATE)
        .expect("Failed to add implicit nodes");

    // Test implicit config nodes.
    let dtree1_nodes = dtree1
        .traverse()
        .map(|dnode| dnode.path())
        .collect::<BTreeSet<String>>();
    let dtree2_nodes = dtree2
        .traverse()
        .map(|dnode| dnode.path())
        .collect::<BTreeSet<String>>();
    assert_eq!(
        dtree2_nodes
            .symmetric_difference(&dtree1_nodes)
            .collect::<Vec<&String>>(),
        vec![
            "/ietf-interfaces:interfaces",
            "/ietf-key-chain:key-chains",
            "/ietf-routing:routing/control-plane-protocols/control-plane-protocol[type='ietf-isis:isis'][name='main']/ietf-isis:isis/authentication",
            "/ietf-routing:routing/control-plane-protocols/control-plane-protocol[type='ietf-isis:isis'][name='main']/ietf-isis:isis/authentication/level-1",
            "/ietf-routing:routing/control-plane-protocols/control-plane-protocol[type='ietf-isis:isis'][name='main']/ietf-isis:isis/authentication/level-2",
            "/ietf-routing:routing/control-plane-protocols/control-plane-protocol[type='ietf-isis:isis'][name='main']/ietf-isis:isis/default-metric",
            "/ietf-routing:routing/control-plane-protocols/control-plane-protocol[type='ietf-isis:isis'][name='main']/ietf-isis:isis/default-metric/level-1",
            "/ietf-routing:routing/control-plane-protocols/control-plane-protocol[type='ietf-isis:isis'][name='main']/ietf-isis:isis/default-metric/level-2",
            "/ietf-routing:routing/control-plane-protocols/control-plane-protocol[type='ietf-isis:isis'][name='main']/ietf-isis:isis/default-metric/value",
            "/ietf-routing:routing/control-plane-protocols/control-plane-protocol[type='ietf-isis:isis'][name='main']/ietf-isis:isis/interfaces",
            "/ietf-routing:routing/control-plane-protocols/control-plane-protocol[type='ietf-isis:isis'][name='main']/ietf-isis:isis/level-type",
            "/ietf-routing:routing/control-plane-protocols/control-plane-protocol[type='ietf-isis:isis'][name='main']/ietf-isis:isis/lsp-mtu",
            "/ietf-routing:routing/control-plane-protocols/control-plane-protocol[type='ietf-isis:isis'][name='main']/ietf-isis:isis/metric-type",
            "/ietf-routing:routing/control-plane-protocols/control-plane-protocol[type='ietf-isis:isis'][name='main']/ietf-isis:isis/metric-type/level-1",
            "/ietf-routing:routing/control-plane-protocols/control-plane-protocol[type='ietf-isis:isis'][name='main']/ietf-isis:isis/metric-type/level-2",
            "/ietf-routing:routing/control-plane-protocols/control-plane-protocol[type='ietf-isis:isis'][name='main']/ietf-isis:isis/metric-type/value",
            "/ietf-routing:routing/control-plane-protocols/control-plane-protocol[type='ietf-isis:isis'][name='main']/ietf-isis:isis/mpls",
            "/ietf-routing:routing/control-plane-protocols/control-plane-protocol[type='ietf-isis:isis'][name='main']/ietf-isis:isis/mpls/ldp",
            "/ietf-routing:routing/control-plane-protocols/control-plane-protocol[type='ietf-isis:isis'][name='main']/ietf-isis:isis/overload",
            "/ietf-routing:routing/control-plane-protocols/control-plane-protocol[type='ietf-isis:isis'][name='main']/ietf-isis:isis/overload/status",
            "/ietf-routing:routing/control-plane-protocols/control-plane-protocol[type='ietf-isis:isis'][name='main']/ietf-isis:isis/preference",
            "/ietf-routing:routing/control-plane-protocols/control-plane-protocol[type='ietf-isis:isis'][name='main']/ietf-isis:isis/spf-control",
            "/ietf-routing:routing/ribs",
        ]
    );
}

#[test]
fn data_diff() {
    let ctx = create_context();
    let dtree1 = parse_json_data(&ctx, JSON_TREE1);
    let dtree2 = parse_json_data(&ctx, JSON_TREE2);
    let dtree_diff = parse_json_diff(&ctx, JSON_DIFF);

    let diff = dtree1
        .diff(&dtree2, DataDiffFlags::DEFAULTS)
        .expect("Failed to compare data trees");
    assert_data_eq!(&diff, &dtree_diff);
}

#[test]
fn data_diff_apply() {
    let ctx = create_context();
    let mut dtree1 = parse_json_data(&ctx, JSON_TREE1);
    let dtree2 = parse_json_data(&ctx, JSON_TREE2);

    let diff = dtree1
        .diff(&dtree2, DataDiffFlags::DEFAULTS)
        .expect("Failed to compare data trees");
    dtree1.diff_apply(&diff).expect("Failed to apply diff");

    assert_data_eq!(&dtree1, &dtree2);
}

#[test]
fn data_diff_reverse() {
    let ctx = create_context();
    let dtree1 = parse_json_data(&ctx, JSON_TREE1);
    let dtree2 = parse_json_data(&ctx, JSON_TREE2);
    let dtree_rdiff = parse_json_data(&ctx, JSON_RDIFF);

    let diff = dtree1
        .diff(&dtree2, DataDiffFlags::DEFAULTS)
        .expect("Failed to compare data trees");
    let rdiff = diff.reverse().expect("Failed to reverse diff");
    assert_data_eq!(&rdiff, &dtree_rdiff);
}

#[test]
fn data_iterator_traverse() {
    let ctx = create_context();
    let dtree1 = parse_json_data(&ctx, JSON_TREE1);

    assert_eq!(
        dtree1
            .traverse()
            .map(|dnode| dnode.path())
            .collect::<Vec<String>>(),
        vec![
            "/ietf-interfaces:interfaces",
            "/ietf-interfaces:interfaces/interface[name='eth/0/0']",
            "/ietf-interfaces:interfaces/interface[name='eth/0/0']/name",
            "/ietf-interfaces:interfaces/interface[name='eth/0/0']/description",
            "/ietf-interfaces:interfaces/interface[name='eth/0/0']/type",
            "/ietf-interfaces:interfaces/interface[name='eth/0/0']/enabled",
            "/ietf-interfaces:interfaces/interface[name='eth/0/1']",
            "/ietf-interfaces:interfaces/interface[name='eth/0/1']/name",
            "/ietf-interfaces:interfaces/interface[name='eth/0/1']/description",
            "/ietf-interfaces:interfaces/interface[name='eth/0/1']/type",
            "/ietf-interfaces:interfaces/interface[name='eth/0/1']/enabled"
        ]
    );
}

#[test]
fn data_iterator_traverse_notification() {
    let ctx = create_context();
    let dtree1 = parse_json_notification(&ctx, JSON_NOTIF1);

    assert_eq!(
        dtree1
            .traverse()
            .map(|dnode| dnode.path().to_owned())
            .collect::<Vec<String>>(),
        vec![
            "/ietf-isis:attempt-to-exceed-max-sequence",
            "/ietf-isis:attempt-to-exceed-max-sequence/routing-protocol-name",
            "/ietf-isis:attempt-to-exceed-max-sequence/isis-level",
            "/ietf-isis:attempt-to-exceed-max-sequence/lsp-id"
        ]
    );
}

#[test]
fn data_iterator_traverse_rpc() {
    let ctx = create_context();
    let dtree1 = parse_json_rpc(&ctx, JSON_RPC1);

    assert_eq!(
        dtree1
            .traverse()
            .map(|dnode| dnode.path())
            .collect::<Vec<String>>(),
        vec![
            "/ietf-isis:clear-adjacency",
            "/ietf-isis:clear-adjacency/routing-protocol-instance-name"
        ]
    );
}

#[test]
fn data_iterator_traverse_action() {
    let ctx = create_context();
    let mut tree1 = DataTreeOwningRef::new_path(
        &ctx,
        "/ietf-routing:routing/ribs/rib[name=\"default\"]/active-route",
        None,
        false,
    )
    .expect("Failed to create OP node");

    tree1
        .parse_restconf_reply_op(
            r###"
{
    "ietf-routing:output": {
        "route": {
            "source-protocol": "direct"
        }
    }
}"###,
            DataFormat::JSON,
            DataParserFlags::empty(),
        )
        .expect("Failed to parse YANG ACTION REPLY");

    assert_eq!(
        tree1
            .tree()
            .traverse()
            .map(|dnode| dnode.path())
            .collect::<Vec<String>>(),
        vec![
            "/ietf-routing:routing",
            "/ietf-routing:routing/ribs",
            "/ietf-routing:routing/ribs/rib[name='default']",
            "/ietf-routing:routing/ribs/rib[name='default']/name",
            "/ietf-routing:routing/ribs/rib[name='default']/active-route",
            "/ietf-routing:routing/ribs/rib[name='default']/active-route/route",
            "/ietf-routing:routing/ribs/rib[name='default']/active-route/route/source-protocol",
        ]
    );

    //
    // Check generic interface
    //

    let tree1 = parse_json_rpc_reply(&ctx, JSON_ACTION1);
    assert_eq!(
        tree1
            .tree()
            .traverse()
            .map(|dnode| dnode.path())
            .collect::<Vec<String>>(),
        vec![
            "/ietf-routing:routing",
            "/ietf-routing:routing/ribs",
            "/ietf-routing:routing/ribs/rib[name='default']",
            "/ietf-routing:routing/ribs/rib[name='default']/name",
            "/ietf-routing:routing/ribs/rib[name='default']/active-route",
            "/ietf-routing:routing/ribs/rib[name='default']/active-route/route",
            "/ietf-routing:routing/ribs/rib[name='default']/active-route/route/source-protocol",
        ]
    );
}

#[test]
fn data_iterator_ancestors() {
    let ctx = create_context();
    let dtree1 = parse_json_data(&ctx, JSON_TREE1);

    assert_eq!(
        dtree1
            .find_path(
                "/ietf-interfaces:interfaces/interface[name='eth/0/0']/type",
            )
            .expect("Failed to lookup data")
            .ancestors()
            .map(|dnode| dnode.path())
            .collect::<Vec<String>>(),
        vec![
            "/ietf-interfaces:interfaces/interface[name='eth/0/0']",
            "/ietf-interfaces:interfaces",
        ]
    );
    assert_eq!(
        dtree1
            .find_path(
                "/ietf-interfaces:interfaces/interface[name='eth/0/0']/type",
            )
            .expect("Failed to lookup data")
            .inclusive_ancestors()
            .map(|dnode| dnode.path())
            .collect::<Vec<String>>(),
        vec![
            "/ietf-interfaces:interfaces/interface[name='eth/0/0']/type",
            "/ietf-interfaces:interfaces/interface[name='eth/0/0']",
            "/ietf-interfaces:interfaces",
        ]
    );
}

#[test]
fn data_iterator_siblings() {
    let ctx = create_context();
    let dtree1 = parse_json_data(&ctx, JSON_TREE1);

    assert_eq!(
        dtree1
            .find_path("/ietf-interfaces:interfaces/interface[name='eth/0/0']")
            .expect("Failed to lookup data")
            .siblings()
            .map(|dnode| dnode.path())
            .collect::<Vec<String>>(),
        vec!["/ietf-interfaces:interfaces/interface[name='eth/0/1']",]
    );
    assert_eq!(
        dtree1
            .find_path("/ietf-interfaces:interfaces/interface[name='eth/0/0']")
            .expect("Failed to lookup data")
            .inclusive_siblings()
            .map(|dnode| dnode.path())
            .collect::<Vec<String>>(),
        vec![
            "/ietf-interfaces:interfaces/interface[name='eth/0/0']",
            "/ietf-interfaces:interfaces/interface[name='eth/0/1']"
        ]
    );
}

#[test]
fn data_iterator_children() {
    let ctx = create_context();
    let dtree1 = parse_json_data(&ctx, JSON_TREE1);

    assert_eq!(
        dtree1
            .find_path("/ietf-interfaces:interfaces")
            .expect("Failed to lookup data")
            .children()
            .map(|dnode| dnode.path())
            .collect::<Vec<String>>(),
        vec![
            "/ietf-interfaces:interfaces/interface[name='eth/0/0']",
            "/ietf-interfaces:interfaces/interface[name='eth/0/1']",
        ]
    );
}

#[test]
fn data_is_default() {
    let ctx = create_context();
    let dtree2 = parse_json_data(&ctx, JSON_TREE2);

    assert_eq!(
        dtree2
            .find_path(
                "/ietf-interfaces:interfaces/interface[name='eth/0/0']/enabled"
            )
            .expect("Failed to lookup data")
            .is_default(),
        false,
    );
    assert_eq!(
        dtree2
            .find_path(
                "/ietf-interfaces:interfaces/interface[name='eth/0/2']/enabled"
            )
            .expect("Failed to lookup data")
            .is_default(),
        true,
    );
}

#[test]
fn data_is_implicit() {
    let mut ctx = Context::new(ContextFlags::NO_YANGLIBRARY)
        .expect("Failed to create context");
    ctx.set_searchdir(SEARCH_DIR)
        .expect("Failed to set YANG search directory");
    ctx.load_module("yang-rs-test", None, &[])
        .expect("Failed to load module");

    // Validation adds the default nodes.
    let mut dtree = DataTree::new(&ctx);
    dtree
        .new_path("/yang-rs-test:types/name", Some("abc"), false)
        .expect("Failed to edit data tree");
    dtree
        .validate(DataValidationFlags::PRESENT)
        .expect("Failed to validate data tree");
    let dnode = dtree
        .find_path("/yang-rs-test:types/timeout")
        .expect("Failed to lookup data");
    assert!(dnode.is_implicit());
    assert!(dnode.is_default());

    // Explicitly configured default values.
    dtree
        .new_path("/yang-rs-test:types/timeout", Some("30"), false)
        .expect("Failed to edit data tree");
    let dnode = dtree
        .find_path("/yang-rs-test:types/timeout")
        .expect("Failed to lookup data");
    assert!(!dnode.is_implicit());
    assert!(dnode.is_default());
}

fn create_test_context() -> Context {
    let mut ctx = Context::new(ContextFlags::NO_YANGLIBRARY)
        .expect("Failed to create context");
    ctx.set_searchdir(SEARCH_DIR)
        .expect("Failed to set YANG search directory");
    ctx.load_module("yang-rs-test", None, &[])
        .expect("Failed to load module");
    ctx
}

#[test]
fn data_must_evaluation() {
    let ctx = create_test_context();
    let snode = ctx.find_path("/yang-rs-test:constraints/limit").unwrap();
    let musts = snode.musts().unwrap().collect::<Vec<_>>();

    let evaluate = |limit, max| {
        let mut dtree = DataTree::new(&ctx);
        dtree
            .new_path("/yang-rs-test:constraints/limit", Some(limit), false)
            .unwrap();
        dtree
            .new_path("/yang-rs-test:constraints/max", Some(max), false)
            .unwrap();
        let dnode = dtree.find_path("/yang-rs-test:constraints/limit").unwrap();
        musts
            .iter()
            .map(|must| must.evaluate(&dnode).unwrap())
            .collect::<Vec<_>>()
    };
    assert_eq!(evaluate("60", "100"), [false, true]);
    assert_eq!(evaluate("10", "5"), [true, false]);
}

#[test]
fn data_eval_when() {
    let ctx = create_test_context();
    let ospf = ctx.find_path("/yang-rs-test:constraints/ospf").unwrap();
    let burst = ctx.find_path("/yang-rs-test:constraints/burst").unwrap();
    let advanced = ctx.find_path("/yang-rs-test:advanced").unwrap();
    let top_burst = ctx.find_path("/yang-rs-test:top-burst").unwrap();
    let parent = Some("/yang-rs-test:constraints");
    let print = |dtree: &DataTree<'_>| {
        dtree
            .print_string(DataFormat::JSON, DataPrinterFlags::WITH_SIBLINGS)
            .unwrap()
    };

    let mut dtree = DataTree::new(&ctx);
    dtree
        .new_path("/yang-rs-test:constraints/level", Some("low"), false)
        .unwrap();
    let before = print(&dtree);
    assert!(!dtree.eval_when(parent, &ospf).unwrap());
    assert!(!dtree.eval_when(parent, &burst).unwrap());
    assert!(!dtree.eval_when(None, &advanced).unwrap());
    assert!(!dtree.eval_when(None, &top_burst).unwrap());
    // The data tree is left untouched.
    assert_eq!(print(&dtree), before);

    dtree
        .new_path("/yang-rs-test:constraints/protocol", Some("ospfv2"), false)
        .unwrap();
    dtree
        .new_path("/yang-rs-test:constraints/level", Some("high"), false)
        .unwrap();
    assert!(dtree.eval_when(parent, &ospf).unwrap());
    assert!(dtree.eval_when(parent, &burst).unwrap());
    assert!(dtree.eval_when(None, &advanced).unwrap());
    assert!(dtree.eval_when(None, &top_burst).unwrap());

    // Nodes without conditions, and missing parents.
    let level = ctx.find_path("/yang-rs-test:constraints/level").unwrap();
    assert!(dtree.eval_when(parent, &level).unwrap());
    assert!(dtree.eval_when(Some("/yang-rs-test:types"), &ospf).is_err());
    assert!(dtree
        .eval_when(Some("/yang-rs-test:types"), &level)
        .is_err());

    // Top-level nodes of empty data trees.
    let mut dtree = DataTree::new(&ctx);
    assert!(!dtree.eval_when(None, &advanced).unwrap());
    assert!(!dtree.eval_when(None, &top_burst).unwrap());
    assert!(dtree.reference().is_none());
}

#[test]
fn data_validate_using_yang_library() {
    let ctx = create_yang_library_context();
    let mut dtree1 = parse_json_data(&ctx, JSON_TREE1);
    let dtree3 = DataTree::parse_string(
        &ctx,
        JSON_TREE3,
        DataFormat::JSON,
        DataParserFlags::STRICT,
        DataValidationFlags::PRESENT,
    );

    // Mandatory node "oper-status" instance does not exist.
    // (path: /ietf-interfaces:interfaces/interface/oper-status)
    assert!(dtree1.validate(DataValidationFlags::PRESENT).is_err());
    assert!(dtree3.is_ok());
}

#[test]
fn data_long_path() {
    let ctx = create_context();
    let name = "x".repeat(5000);
    let list = format!("/ietf-interfaces:interfaces/interface[name='{name}']");

    let mut dtree = DataTree::new(&ctx);
    dtree
        .new_path(&list, None, false)
        .expect("Failed to edit data tree");

    let paths = dtree.traverse().map(|dnode| dnode.path());
    assert_eq!(
        paths.collect::<Vec<_>>(),
        [
            "/ietf-interfaces:interfaces".to_owned(),
            list.clone(),
            format!("{list}/name"),
        ]
    );
}
