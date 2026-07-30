use std::collections::BTreeSet;

use jvm_class::*;

mod common;

use common::{JAVA_8, all_fixtures, fixture};

fn attribute_name(attribute: &AttributeInfo<'_>) -> String {
    match attribute {
        AttributeInfo::SourceFile { .. } => "SourceFile".into(),
        AttributeInfo::InnerClasses { .. } => "InnerClasses".into(),
        AttributeInfo::EnclosingMethod { .. } => "EnclosingMethod".into(),
        AttributeInfo::SourceDebugExtension { .. } => "SourceDebugExtension".into(),
        AttributeInfo::BootstrapMethods { .. } => "BootstrapMethods".into(),
        AttributeInfo::ConstantValue { .. } => "ConstantValue".into(),
        AttributeInfo::Code { .. } => "Code".into(),
        AttributeInfo::Exceptions { .. } => "Exceptions".into(),
        AttributeInfo::RuntimeVisibleParameterAnnotations { .. } => {
            "RuntimeVisibleParameterAnnotations".into()
        }
        AttributeInfo::RuntimeInvisibleParameterAnnotations { .. } => {
            "RuntimeInvisibleParameterAnnotations".into()
        }
        AttributeInfo::AnnotationDefault { .. } => "AnnotationDefault".into(),
        AttributeInfo::MethodParameters { .. } => "MethodParameters".into(),
        AttributeInfo::Synthetic => "Synthetic".into(),
        AttributeInfo::Deprecated => "Deprecated".into(),
        AttributeInfo::Signature { .. } => "Signature".into(),
        AttributeInfo::RuntimeVisibleAnnotations { .. } => "RuntimeVisibleAnnotations".into(),
        AttributeInfo::RuntimeInvisibleAnnotations { .. } => "RuntimeInvisibleAnnotations".into(),
        AttributeInfo::LineNumberTable { .. } => "LineNumberTable".into(),
        AttributeInfo::LocalVariableTable { .. } => "LocalVariableTable".into(),
        AttributeInfo::LocalVariableTypeTable { .. } => "LocalVariableTypeTable".into(),
        AttributeInfo::StackMapTable { .. } => "StackMapTable".into(),
        AttributeInfo::RuntimeVisibleTypeAnnotations { .. } => {
            "RuntimeVisibleTypeAnnotations".into()
        }
        AttributeInfo::RuntimeInvisibleTypeAnnotations { .. } => {
            "RuntimeInvisibleTypeAnnotations".into()
        }
        AttributeInfo::Unknown { name, .. } => format!("Unknown({name})"),
    }
}

fn walk_attributes<'a>(class: &'a Class<'a>) -> Vec<&'a AttributeInfo<'a>> {
    fn collect<'a>(attributes: &'a [AttributeInfo<'a>], out: &mut Vec<&'a AttributeInfo<'a>>) {
        for attribute in attributes {
            out.push(attribute);

            if let AttributeInfo::Code { attributes, .. } = attribute {
                collect(attributes, out);
            }
        }
    }

    let mut out = Vec::new();

    collect(&class.attributes, &mut out);

    for field in &class.fields {
        collect(&field.attributes, &mut out);
    }

    for method in &class.methods {
        collect(&method.attributes, &mut out);
    }

    out
}

fn attribute_names(class: &Class<'_>) -> BTreeSet<String> {
    walk_attributes(class)
        .into_iter()
        .map(attribute_name)
        .collect()
}

fn method<'a, 'c>(class: &'a Class<'c>, name: &str) -> &'a MethodInfo<'c> {
    class
        .methods
        .iter()
        .find(|method| {
            class
                .constant_pool
                .utf8(method.name_index)
                .and_then(|utf8| utf8.decode_owned())
                .is_ok_and(|found| found == name)
        })
        .unwrap_or_else(|| panic!("no method named {name}"))
}

fn field<'a, 'c>(class: &'a Class<'c>, name: &str) -> &'a FieldInfo<'c> {
    class
        .fields
        .iter()
        .find(|field| {
            class
                .constant_pool
                .utf8(field.name_index)
                .and_then(|utf8| utf8.decode_owned())
                .is_ok_and(|found| found == name)
        })
        .unwrap_or_else(|| panic!("no field named {name}"))
}

fn string_constant<'a>(class: &Class<'a>, name: &str) -> Cesu8Bytes<'a> {
    let index = field(class, name)
        .attributes
        .iter()
        .find_map(|attribute| match attribute {
            AttributeInfo::ConstantValue {
                constantvalue_index,
            } => Some(*constantvalue_index),
            _ => None,
        })
        .expect("field has no ConstantValue attribute");

    match class.constant_pool.get(index).unwrap() {
        ConstantPoolInfo::String { string_index } => {
            class.constant_pool.utf8(*string_index).unwrap()
        }
        other => panic!("expected a String constant, found {}", other.kind()),
    }
}

#[test]
fn every_fixture_parses() {
    let fixtures = all_fixtures();

    assert!(
        fixtures.len() >= 20,
        "expected the whole fixture set, found {} files",
        fixtures.len()
    );

    for (name, bytes) in &fixtures {
        let class = Class::parse(bytes).unwrap_or_else(|error| panic!("{name}: {error}"));

        assert_eq!(class.major_version, JAVA_8, "{name}");
        assert_eq!(class.minor_version, 0, "{name}");
        assert!(!class.name().unwrap().is_empty(), "{name}");
        assert!(class.super_class.is_some(), "{name}");
        assert!(!class.constant_pool.is_empty(), "{name}");

        for attribute in walk_attributes(&class) {
            if let AttributeInfo::Unknown { name: unknown, .. } = attribute {
                assert!(
                    unknown != "Code" && unknown != "SourceFile",
                    "{name}: {unknown} fell through to Unknown"
                );
            }
        }
    }
}

#[test]
fn fixtures_cover_every_attribute() {
    let mut seen = BTreeSet::new();

    for (_, bytes) in all_fixtures() {
        let class = Class::parse(&bytes).unwrap();

        seen.extend(attribute_names(&class));
    }

    let expected = [
        "AnnotationDefault",
        "BootstrapMethods",
        "Code",
        "ConstantValue",
        "Deprecated",
        "EnclosingMethod",
        "Exceptions",
        "InnerClasses",
        "LineNumberTable",
        "LocalVariableTable",
        "LocalVariableTypeTable",
        "MethodParameters",
        "RuntimeInvisibleAnnotations",
        "RuntimeInvisibleParameterAnnotations",
        "RuntimeInvisibleTypeAnnotations",
        "RuntimeVisibleAnnotations",
        "RuntimeVisibleParameterAnnotations",
        "RuntimeVisibleTypeAnnotations",
        "Signature",
        "SourceFile",
        "StackMapTable",
    ];

    for name in expected {
        assert!(
            seen.contains(name),
            "no fixture produced a {name} attribute"
        );
    }
}

#[test]
fn minimal_class() {
    let bytes = fixture("Minimal.class");
    let class = Class::parse(&bytes).unwrap();

    assert_eq!(class.name().unwrap(), "Minimal");

    let super_name = class
        .constant_pool
        .class_name_index(class.super_class.unwrap())
        .unwrap();
    assert_eq!(
        class
            .constant_pool
            .utf8(super_name)
            .unwrap()
            .decode_owned()
            .unwrap(),
        "java/lang/Object"
    );

    assert!(class.access_flags.contains(ClassAccessFlags::SUPER));
    assert!(class.interfaces.is_empty());
    assert!(class.fields.is_empty());
    assert_eq!(class.methods.len(), 1);
    assert!(attribute_names(&class).contains("SourceFile"));
}

#[test]
fn packaged_class_name_is_internal() {
    let bytes = fixture("pkg/Packaged.class");
    let class = Class::parse(&bytes).unwrap();

    assert_eq!(class.name().unwrap(), "pkg/Packaged");
}

#[test]
fn sample_covers_every_constant_pool_tag() {
    let bytes = fixture("Sample.class");
    let class = Class::parse(&bytes).unwrap();

    let kinds: BTreeSet<_> = class
        .constant_pool
        .iter()
        .map(|(_, entry)| entry.kind())
        .collect();

    for kind in [
        "Utf8",
        "Integer",
        "Float",
        "Long",
        "Double",
        "Class",
        "String",
        "FieldRef",
        "MethodRef",
        "InterfaceMethodRef",
        "NameAndType",
        "MethodHandle",
        "MethodType",
        "InvokeDynamic",
    ] {
        assert!(kinds.contains(kind), "Sample has no {kind} entry");
    }
}

#[test]
fn wide_constants_reserve_a_slot() {
    let bytes = fixture("Sample.class");
    let class = Class::parse(&bytes).unwrap();
    let pool = &class.constant_pool;

    let mut wide = 0;

    for (index, entry) in pool.iter() {
        if entry.slot_width() == 2 {
            wide += 1;

            assert!(matches!(
                pool.get(index + 1),
                Err(Error::ConstantPoolIndexUnusable { .. })
            ));
        }
    }

    assert!(wide >= 2, "Sample should hold a Long and a Double");

    assert_eq!(pool.iter().count(), pool.len() - 1 - wide);
}

#[test]
fn constant_values_have_the_declared_types() {
    let bytes = fixture("Sample.class");
    let class = Class::parse(&bytes).unwrap();

    let constant = |name: &str| {
        let index = field(&class, name)
            .attributes
            .iter()
            .find_map(|attribute| match attribute {
                AttributeInfo::ConstantValue {
                    constantvalue_index,
                } => Some(*constantvalue_index),
                _ => None,
            })
            .unwrap_or_else(|| panic!("{name} has no ConstantValue"));

        class.constant_pool.get(index).unwrap().kind()
    };

    assert_eq!(constant("INT"), "Integer");
    assert_eq!(constant("LONG"), "Long");
    assert_eq!(constant("FLOAT"), "Float");
    assert_eq!(constant("DOUBLE"), "Double");
    assert_eq!(constant("STRING"), "String");
}

#[test]
fn cesu8_strings_decode() {
    let bytes = fixture("Sample.class");
    let class = Class::parse(&bytes).unwrap();

    let nul = string_constant(&class, "NUL");
    assert_eq!(nul.as_bytes(), b"a\xC0\x80b");
    assert_eq!(nul.decode().unwrap(), "a\0b");

    let astral = string_constant(&class, "ASTRAL");
    assert_eq!(astral.decode().unwrap(), "🦀 crab");
    assert_ne!(
        astral.as_bytes(),
        "🦀 crab".as_bytes(),
        "a surrogate pair should not match plain UTF-8"
    );

    let cyrillic = string_constant(&class, "CYRILLIC");
    assert_eq!(cyrillic.as_bytes(), "привет".as_bytes());
    assert_eq!(cyrillic.decode().unwrap(), "привет");

    let names: BTreeSet<_> = class
        .fields
        .iter()
        .map(|field| {
            class
                .constant_pool
                .utf8(field.name_index)
                .unwrap()
                .decode_owned()
                .unwrap()
        })
        .collect();
    assert!(names.contains("поле"));
}

#[test]
fn access_flags_match_the_source() {
    let bytes = fixture("Sample.class");
    let class = Class::parse(&bytes).unwrap();

    assert!(class.access_flags.contains(ClassAccessFlags::PUBLIC));

    let flags = |name: &str| method(&class, name).access_flags;

    assert!(flags("nativeMethod").contains(MethodAccessFlags::NATIVE));
    assert!(flags("locked").contains(MethodAccessFlags::SYNCHRONIZED));
    assert!(flags("strict").contains(MethodAccessFlags::STRICT));
    assert!(flags("exchange").contains(MethodAccessFlags::VARARGS));

    let mutable = field(&class, "mutable").access_flags;
    assert!(mutable.contains(FieldAccessFlags::PRIVATE | FieldAccessFlags::VOLATILE));
    assert!(mutable.contains(FieldAccessFlags::TRANSIENT));

    assert!(
        field(&class, "INT")
            .access_flags
            .contains(FieldAccessFlags::STATIC | FieldAccessFlags::FINAL)
    );

    let bridge = class.methods.iter().any(|method| {
        method
            .access_flags
            .contains(MethodAccessFlags::BRIDGE | MethodAccessFlags::SYNTHETIC)
    });
    assert!(bridge, "Sample should hold a bridge method");
}

#[test]
fn code_attribute_details() {
    let bytes = fixture("Sample.class");
    let class = Class::parse(&bytes).unwrap();

    let code = |name: &str| {
        method(&class, name)
            .attributes
            .iter()
            .find_map(|attribute| match attribute {
                AttributeInfo::Code {
                    max_stack,
                    max_locals,
                    code,
                    exception_table,
                    attributes,
                } => Some((*max_stack, *max_locals, *code, exception_table, attributes)),
                _ => None,
            })
            .unwrap_or_else(|| panic!("{name} has no Code attribute"))
    };

    let (max_stack, max_locals, body, exception_table, attributes) = code("handlers");

    assert!(max_stack > 0 && max_locals > 0);
    assert!(!body.is_empty());
    assert!(
        exception_table.len() >= 2,
        "a catch and a finally should both be listed"
    );

    assert!(
        exception_table.iter().any(|handler| {
            handler.catch_type.is_none() && handler.start_pc <= handler.handler_pc
        })
    );

    assert!(
        exception_table
            .iter()
            .filter_map(|handler| handler.catch_type)
            .all(|catch| class.constant_pool.class_name_index(catch).is_ok())
    );

    let nested: BTreeSet<_> = attributes.iter().map(attribute_name).collect();
    assert!(nested.contains("LineNumberTable"));
    assert!(nested.contains("LocalVariableTable"));

    assert!(
        method(&class, "nativeMethod")
            .attributes
            .iter()
            .all(|attribute| !matches!(attribute, AttributeInfo::Code { .. }))
    );

    let (_, _, _, _, frames_attributes) = code("frames");
    let frames = frames_attributes
        .iter()
        .find_map(|attribute| match attribute {
            AttributeInfo::StackMapTable { entries } => Some(entries),
            _ => None,
        })
        .expect("frames has no StackMapTable");

    assert!(frames.len() >= 4);
    assert!(frames.iter().any(|frame| matches!(
        frame,
        StackMapFrame::Full { .. } | StackMapFrame::Append { .. } | StackMapFrame::Chop { .. }
    )));
}

#[test]
fn lambdas_produce_bootstrap_methods() {
    let bytes = fixture("Sample.class");
    let class = Class::parse(&bytes).unwrap();

    let bootstrap_methods = class
        .attributes
        .iter()
        .find_map(|attribute| match attribute {
            AttributeInfo::BootstrapMethods { bootstrap_methods } => Some(bootstrap_methods),
            _ => None,
        })
        .expect("no BootstrapMethods attribute");

    assert!(!bootstrap_methods.is_empty());

    for bootstrap in bootstrap_methods {
        assert!(matches!(
            class.constant_pool.get(bootstrap.bootstrap_method_ref),
            Ok(ConstantPoolInfo::MethodHandle { .. })
        ));

        for &argument in &bootstrap.bootstrap_arguments {
            assert!(class.constant_pool.get(argument).is_ok());
        }
    }

    for (_, entry) in class.constant_pool.iter() {
        match entry {
            ConstantPoolInfo::InvokeDynamic {
                bootstrap_method_attr_index,
                name_and_type_index,
            } => {
                assert!((*bootstrap_method_attr_index as usize) < bootstrap_methods.len());
                assert!(
                    class
                        .constant_pool
                        .name_and_type(*name_and_type_index)
                        .is_ok()
                );
            }
            ConstantPoolInfo::MethodHandle { reference_kind, .. } => {
                assert!(matches!(
                    reference_kind,
                    ReferenceKind::InvokeStatic
                        | ReferenceKind::InvokeVirtual
                        | ReferenceKind::InvokeSpecial
                        | ReferenceKind::NewInvokeSpecial
                        | ReferenceKind::InvokeInterface
                        | ReferenceKind::GetField
                        | ReferenceKind::GetStatic
                        | ReferenceKind::PutField
                        | ReferenceKind::PutStatic
                ));
            }
            _ => {}
        }
    }
}

#[test]
fn inner_and_enclosing_classes() {
    let outer_bytes = fixture("Sample.class");
    let outer = Class::parse(&outer_bytes).unwrap();

    let classes = outer
        .attributes
        .iter()
        .find_map(|attribute| match attribute {
            AttributeInfo::InnerClasses { classes } => Some(classes),
            _ => None,
        })
        .expect("no InnerClasses attribute");

    assert!(classes.len() >= 4);

    let names: BTreeSet<_> = classes
        .iter()
        .map(|inner| {
            let name = outer
                .constant_pool
                .class_name_index(inner.inner_class_info_index)
                .unwrap();

            outer
                .constant_pool
                .utf8(name)
                .unwrap()
                .decode_owned()
                .unwrap()
        })
        .collect();

    assert!(names.contains("Sample$Nested"));
    assert!(names.contains("Sample$Inner"));
    assert!(names.contains("Sample$Callback"));

    assert!(classes.iter().any(|inner| {
        inner
            .inner_class_access_flags
            .contains(InnerClassAccessFlags::STATIC)
    }));

    let anonymous_bytes = fixture("Sample$1.class");
    let anonymous = Class::parse(&anonymous_bytes).unwrap();

    let (class_index, method_index) = anonymous
        .attributes
        .iter()
        .find_map(|attribute| match attribute {
            AttributeInfo::EnclosingMethod {
                class_index,
                method_index,
            } => Some((*class_index, *method_index)),
            _ => None,
        })
        .expect("no EnclosingMethod attribute");

    let enclosing = anonymous
        .constant_pool
        .class_name_index(class_index)
        .unwrap();
    assert_eq!(
        anonymous
            .constant_pool
            .utf8(enclosing)
            .unwrap()
            .decode_owned()
            .unwrap(),
        "Sample"
    );

    let (name_index, _) = anonymous
        .constant_pool
        .name_and_type(method_index.expect("anonymous class declared inside a method"))
        .unwrap();
    assert_eq!(
        anonymous
            .constant_pool
            .utf8(name_index)
            .unwrap()
            .decode_owned()
            .unwrap(),
        "anonymous"
    );
}

#[test]
fn interface_and_enum_flags() {
    let interface_bytes = fixture("Interfaces.class");
    let interface = Class::parse(&interface_bytes).unwrap();

    assert!(
        interface
            .access_flags
            .contains(ClassAccessFlags::INTERFACE | ClassAccessFlags::ABSTRACT)
    );
    assert!(!interface.access_flags.contains(ClassAccessFlags::SUPER));

    assert!(
        method(&interface, "twice")
            .attributes
            .iter()
            .any(|attribute| { matches!(attribute, AttributeInfo::Code { .. }) })
    );
    assert!(
        method(&interface, "identity")
            .access_flags
            .contains(MethodAccessFlags::ABSTRACT)
    );

    let enum_bytes = fixture("Colors.class");
    let colors = Class::parse(&enum_bytes).unwrap();

    assert!(colors.access_flags.contains(ClassAccessFlags::ENUM));
    assert!(
        field(&colors, "RED")
            .access_flags
            .contains(FieldAccessFlags::ENUM | FieldAccessFlags::STATIC)
    );
    assert!(
        field(&colors, "$VALUES")
            .access_flags
            .contains(FieldAccessFlags::SYNTHETIC)
    );

    let body_bytes = fixture("Colors$1.class");
    let body = Class::parse(&body_bytes).unwrap();
    assert_eq!(body.name().unwrap(), "Colors$1");
}

#[test]
fn annotation_defaults_cover_every_element_value_tag() {
    let bytes = fixture("Marker.class");
    let class = Class::parse(&bytes).unwrap();

    assert!(class.access_flags.contains(ClassAccessFlags::ANNOTATION));
    assert!(class.access_flags.contains(ClassAccessFlags::INTERFACE));

    let defaults: Vec<_> = class
        .methods
        .iter()
        .flat_map(|method| &method.attributes)
        .filter_map(|attribute| match attribute {
            AttributeInfo::AnnotationDefault { default_value } => Some(default_value),
            _ => None,
        })
        .collect();

    assert_eq!(defaults.len(), 13, "one per element with a default");

    let mut const_tags = BTreeSet::new();
    let mut kinds = BTreeSet::new();

    for value in defaults {
        match value {
            ElementValue::Const { tag, .. } => {
                const_tags.insert(*tag as char);
                kinds.insert("const");
            }
            ElementValue::Enum { .. } => {
                kinds.insert("enum");
            }
            ElementValue::Class { .. } => {
                kinds.insert("class");
            }
            ElementValue::Annotation { .. } => {
                kinds.insert("annotation");
            }
            ElementValue::Array { .. } => {
                kinds.insert("array");
            }
        }
    }

    assert_eq!(
        const_tags,
        "BCDFIJSZs".chars().collect(),
        "every primitive and string tag should appear"
    );
    assert_eq!(
        kinds,
        ["annotation", "array", "class", "const", "enum"]
            .into_iter()
            .collect()
    );
}

#[test]
fn annotations_on_class_method_and_parameter() {
    let bytes = fixture("Sample.class");
    let class = Class::parse(&bytes).unwrap();

    let visible = class
        .attributes
        .iter()
        .find_map(|attribute| match attribute {
            AttributeInfo::RuntimeVisibleAnnotations { annotations } => Some(annotations),
            _ => None,
        })
        .expect("no RuntimeVisibleAnnotations on the class");

    let type_name = |index| {
        class
            .constant_pool
            .utf8(index)
            .unwrap()
            .decode_owned()
            .unwrap()
    };

    let marker = visible
        .iter()
        .find(|annotation| type_name(annotation.type_index) == "LMarker;")
        .expect("@Marker is missing");

    assert!(
        marker.element_value_pairs.len() >= 4,
        "name, numbers, nested and kind were all set"
    );
    assert!(
        marker
            .element_value_pairs
            .iter()
            .any(|pair| matches!(pair.value, ElementValue::Array { .. }))
    );

    assert!(
        class.attributes.iter().any(|attribute| matches!(
            attribute,
            AttributeInfo::RuntimeInvisibleAnnotations { .. }
        ))
    );

    let exchange = method(&class, "exchange");

    let visible_parameters = exchange
        .attributes
        .iter()
        .find_map(|attribute| match attribute {
            AttributeInfo::RuntimeVisibleParameterAnnotations {
                parameter_annotations,
            } => Some(parameter_annotations),
            _ => None,
        })
        .expect("no RuntimeVisibleParameterAnnotations");

    assert_eq!(visible_parameters.len(), 3);
    assert_eq!(
        visible_parameters
            .iter()
            .filter(|annotations| !annotations.is_empty())
            .count(),
        1
    );

    assert!(exchange.attributes.iter().any(|attribute| matches!(
        attribute,
        AttributeInfo::RuntimeInvisibleParameterAnnotations { .. }
    )));

    assert!(
        method(&class, "deprecated")
            .attributes
            .iter()
            .any(|attribute| matches!(attribute, AttributeInfo::Deprecated))
    );
}

#[test]
fn method_parameters_and_signatures() {
    let bytes = fixture("Sample.class");
    let class = Class::parse(&bytes).unwrap();

    let exchange = method(&class, "exchange");

    let parameters = exchange
        .attributes
        .iter()
        .find_map(|attribute| match attribute {
            AttributeInfo::MethodParameters { parameters } => Some(parameters),
            _ => None,
        })
        .expect("no MethodParameters attribute");

    let names: Vec<_> = parameters
        .iter()
        .map(|parameter| {
            class
                .constant_pool
                .utf8(parameter.name_index.expect("parameter without a name"))
                .unwrap()
                .decode_owned()
                .unwrap()
        })
        .collect();

    assert_eq!(names, ["key", "value", "rest"]);

    let signature = exchange
        .attributes
        .iter()
        .find_map(|attribute| match attribute {
            AttributeInfo::Signature { signature_index } => Some(*signature_index),
            _ => None,
        })
        .expect("no Signature attribute");

    assert!(
        class
            .constant_pool
            .utf8(signature)
            .unwrap()
            .decode_owned()
            .unwrap()
            .starts_with('<')
    );

    let exceptions = exchange
        .attributes
        .iter()
        .find_map(|attribute| match attribute {
            AttributeInfo::Exceptions {
                exception_index_table,
            } => Some(exception_index_table),
            _ => None,
        })
        .expect("no Exceptions attribute");

    assert_eq!(exceptions.len(), 1);
    assert!(class.constant_pool.class_name_index(exceptions[0]).is_ok());

    let bytes = fixture("Annotated.class");
    let annotated = Class::parse(&bytes).unwrap();

    assert!(attribute_names(&annotated).contains("LocalVariableTypeTable"));
}

#[test]
fn type_annotation_targets() {
    let bytes = fixture("Annotated.class");
    let class = Class::parse(&bytes).unwrap();

    let mut targets = BTreeSet::new();
    let mut paths = 0;
    let mut invisible = 0;

    for attribute in walk_attributes(&class) {
        let annotations = match attribute {
            AttributeInfo::RuntimeVisibleTypeAnnotations { annotations } => annotations,
            AttributeInfo::RuntimeInvisibleTypeAnnotations { annotations } => {
                invisible += annotations.len();
                annotations
            }
            _ => continue,
        };

        for annotation in annotations {
            targets.insert(match &annotation.target {
                TypeAnnotationTarget::TypeParameter { .. } => "type parameter",
                TypeAnnotationTarget::SuperType { .. } => "supertype",
                TypeAnnotationTarget::TypeParameterBound { .. } => "type parameter bound",
                TypeAnnotationTarget::Empty => "empty",
                TypeAnnotationTarget::FormalParameter { .. } => "formal parameter",
                TypeAnnotationTarget::Throws { .. } => "throws",
                TypeAnnotationTarget::LocalVar { .. } => "local variable",
                TypeAnnotationTarget::Catch { .. } => "catch",
                TypeAnnotationTarget::Offset { .. } => "offset",
                TypeAnnotationTarget::TypeArgument { .. } => "type argument",
            });

            if !annotation.target_path.path.is_empty() {
                paths += 1;
            }

            assert!(class.constant_pool.utf8(annotation.type_index).is_ok());
        }
    }

    for target in [
        "type parameter",
        "supertype",
        "type parameter bound",
        "empty",
        "formal parameter",
        "throws",
        "local variable",
        "catch",
        "offset",
        "type argument",
    ] {
        assert!(targets.contains(target), "no annotation targets a {target}");
    }

    assert!(paths > 0, "no annotation carries a non-empty type_path");
    assert!(invisible > 0, "no invisible type annotation");
}
