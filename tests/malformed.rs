use jvm_class::*;

mod common;

use common::{ClassBuilder, JAVA_8, fixture, push_u16};

fn with_constructor(builder: &mut ClassBuilder) {
    let mut code = Vec::new();
    push_u16(&mut code, 1);
    push_u16(&mut code, 1);
    code.extend_from_slice(&3u32.to_be_bytes());
    code.extend_from_slice(&[0x2A, 0xB7, 0x00]);
    push_u16(&mut code, 0);
    push_u16(&mut code, 0);

    let attribute = builder.attribute("Code", &code);

    builder.method(0x0001, "<init>", "()V", &[attribute]);
}

#[test]
fn handwritten_class_parses() {
    let mut builder = ClassBuilder::new();
    with_constructor(&mut builder);

    let source_file = builder.utf8_entry("Generated.java");
    let attribute = builder.attribute("SourceFile", &source_file.to_be_bytes());
    builder.class_attribute(&attribute);

    let bytes = builder.build();
    let class = Class::parse(&bytes).unwrap();

    assert_eq!(class.name().unwrap(), "Generated");
    assert_eq!(class.major_version, JAVA_8);
    assert_eq!(class.methods.len(), 1);
    assert!(matches!(
        class.attributes.as_slice(),
        [AttributeInfo::SourceFile { .. }]
    ));
}

#[test]
fn missing_super_class_is_none() {
    let mut builder = ClassBuilder::new();
    builder.super_class = 0;

    let bytes = builder.build();
    let class = Class::parse(&bytes).unwrap();

    assert!(class.super_class.is_none());
}

#[test]
fn interfaces_are_resolved() {
    let mut builder = ClassBuilder::new();
    let runnable = builder.class_entry("java/lang/Runnable");
    builder.interfaces = vec![runnable];

    let bytes = builder.build();
    let class = Class::parse(&bytes).unwrap();

    assert_eq!(class.interfaces, [runnable]);

    let mut builder = ClassBuilder::new();
    let utf8 = builder.utf8_entry("java/lang/Runnable");
    builder.interfaces = vec![utf8];

    assert!(matches!(
        Class::parse(&builder.build()),
        Err(Error::UnexpectedConstantPoolEntry {
            expected: "Class",
            found: "Utf8",
            ..
        })
    ));
}

#[test]
fn invalid_magic() {
    let mut builder = ClassBuilder::new();
    builder.magic = 0xDEAD_BEEF;

    assert!(matches!(
        Class::parse(&builder.build()),
        Err(Error::InvalidMagic { magic: 0xDEAD_BEEF })
    ));
}

#[test]
fn unsupported_versions() {
    for major_version in [0, 44, 53, 65, u16::MAX] {
        let mut builder = ClassBuilder::new();
        builder.major_version = major_version;

        let error = Class::parse(&builder.build()).unwrap_err();

        assert!(
            matches!(error, Error::UnsupportedVersion { major_version: found, .. } if found == major_version),
            "major version {major_version} should be rejected, got {error}"
        );
    }

    for major_version in 45..=52 {
        let mut builder = ClassBuilder::new();
        builder.major_version = major_version;
        builder.minor_version = 3;

        let bytes = builder.build();
        let class = Class::parse(&bytes).unwrap();

        assert_eq!(class.major_version, major_version);
        assert_eq!(class.minor_version, 3);
    }
}

#[test]
fn constant_pool_count_of_zero() {
    let mut builder = ClassBuilder::new();
    builder.constant_pool_count = Some(0);

    assert!(matches!(
        Class::parse(&builder.build()),
        Err(Error::InvalidConstantPoolCount { count: 0 })
    ));
}

#[test]
fn invalid_constant_pool_tag() {
    let mut builder = ClassBuilder::new();
    builder.raw_entry(&[2, 0, 0], 1);

    assert!(matches!(
        Class::parse(&builder.build()),
        Err(Error::InvalidConstantPoolTag { tag: 2 })
    ));
}

#[test]
fn wide_constant_overflows_the_pool() {
    let mut builder = ClassBuilder::new();
    builder.long_entry(1);

    let bytes = builder.build();
    let declared = u16::from_be_bytes([bytes[8], bytes[9]]);

    builder.constant_pool_count = Some(declared - 1);

    assert!(matches!(
        Class::parse(&builder.build()),
        Err(Error::ConstantPoolOverflow { .. })
    ));
}

#[test]
fn constant_pool_index_errors() {
    let mut builder = ClassBuilder::new();
    let long = builder.long_entry(0x0102_0304_0506_0708);
    let utf8 = builder.utf8_entry("not a class");

    let bytes = builder.build();
    let class = Class::parse(&bytes).unwrap();
    let pool = &class.constant_pool;

    assert!(matches!(
        pool.get(0),
        Err(Error::ConstantPoolIndexOutOfBounds { index: 0, .. })
    ));
    assert!(matches!(
        pool.get(u16::MAX),
        Err(Error::ConstantPoolIndexOutOfBounds { .. })
    ));
    assert!(matches!(
        pool.get(long + 1),
        Err(Error::ConstantPoolIndexUnusable { .. })
    ));

    assert!(matches!(
        pool.class_name_index(utf8),
        Err(Error::UnexpectedConstantPoolEntry {
            expected: "Class",
            found: "Utf8",
            ..
        })
    ));
    assert!(matches!(
        pool.utf8(long),
        Err(Error::UnexpectedConstantPoolEntry {
            expected: "Utf8",
            found: "Long",
            ..
        })
    ));
    assert!(matches!(
        pool.name_and_type(utf8),
        Err(Error::UnexpectedConstantPoolEntry {
            expected: "NameAndType",
            ..
        })
    ));

    assert!(pool.expect_constant_value(long).is_ok());
    assert!(matches!(
        pool.expect_constant_value(utf8),
        Err(Error::UnexpectedConstantPoolEntry { .. })
    ));
}

#[test]
fn this_class_must_be_a_class_entry() {
    let mut builder = ClassBuilder::new();
    builder.this_class = builder.utf8_entry("Generated");

    assert!(matches!(
        Class::parse(&builder.build()),
        Err(Error::UnexpectedConstantPoolEntry {
            expected: "Class",
            ..
        })
    ));

    let mut builder = ClassBuilder::new();
    builder.this_class = 4242;

    assert!(matches!(
        Class::parse(&builder.build()),
        Err(Error::ConstantPoolIndexOutOfBounds { index: 4242, .. })
    ));
}

#[test]
fn invalid_reference_kind() {
    for kind in [0u8, 10, u8::MAX] {
        let mut builder = ClassBuilder::new();
        let target = builder.method_ref_entry("Generated", "run", "()V");
        builder.method_handle_entry(kind, target);

        let error = Class::parse(&builder.build()).unwrap_err();

        assert!(
            matches!(error, Error::InvalidReferenceKind { kind: found } if found == kind),
            "reference kind {kind} should be rejected, got {error}"
        );
    }

    for kind in 1..=9 {
        let mut builder = ClassBuilder::new();
        let target = builder.method_ref_entry("Generated", "run", "()V");
        let handle = builder.method_handle_entry(kind, target);
        builder.method_type_entry("()V");

        let bytes = builder.build();
        let class = Class::parse(&bytes).unwrap();

        assert!(matches!(
            class.constant_pool.get(handle),
            Ok(ConstantPoolInfo::MethodHandle { .. })
        ));
    }
}

#[test]
fn floating_point_constants_keep_their_bits() {
    let signalling = f32::from_bits(0x7F80_0001);
    let payload = f64::from_bits(0x7FF8_0000_DEAD_BEEF);

    let mut builder = ClassBuilder::new();
    let float = builder.float_entry(signalling);
    let double = builder.double_entry(payload);
    let negative_zero = builder.double_entry(-0.0);

    let bytes = builder.build();
    let class = Class::parse(&bytes).unwrap();

    let ConstantPoolInfo::Float { value } = class.constant_pool.get(float).unwrap() else {
        panic!("expected a Float entry");
    };
    assert_eq!(value.to_bits(), signalling.to_bits());

    let ConstantPoolInfo::Double { value } = class.constant_pool.get(double).unwrap() else {
        panic!("expected a Double entry");
    };
    assert_eq!(value.to_bits(), payload.to_bits());

    let ConstantPoolInfo::Double { value } = class.constant_pool.get(negative_zero).unwrap() else {
        panic!("expected a Double entry");
    };
    assert!(value.is_sign_negative());
}

#[test]
fn marker_and_raw_attributes() {
    let mut builder = ClassBuilder::new();

    let synthetic = builder.attribute("Synthetic", &[]);
    let deprecated = builder.attribute("Deprecated", &[]);
    let debug = builder.attribute("SourceDebugExtension", b"SMAP\n\xFF\xFEnot utf-8");
    let unknown = builder.attribute("HotSpotSecretSauce", &[1, 2, 3, 4]);

    builder.field(
        0x0002,
        "hidden",
        "I",
        &[synthetic.clone(), deprecated.clone()],
    );
    builder.class_attribute(&debug);
    builder.class_attribute(&unknown);
    builder.class_attribute(&synthetic);

    let bytes = builder.build();
    let class = Class::parse(&bytes).unwrap();

    assert!(matches!(
        class.fields[0].attributes.as_slice(),
        [AttributeInfo::Synthetic, AttributeInfo::Deprecated]
    ));

    let AttributeInfo::SourceDebugExtension { debug_extension } = &class.attributes[0] else {
        panic!("expected SourceDebugExtension");
    };
    assert_eq!(*debug_extension, b"SMAP\n\xFF\xFEnot utf-8");

    let AttributeInfo::Unknown { name, info } = &class.attributes[1] else {
        panic!("expected an Unknown attribute");
    };
    assert_eq!(name, "HotSpotSecretSauce");
    assert_eq!(*info, [1, 2, 3, 4]);
}

#[test]
fn attribute_length_mismatch() {
    let mut builder = ClassBuilder::new();

    let source_file = builder.utf8_entry("Generated.java");
    let mut body = source_file.to_be_bytes().to_vec();
    body.extend_from_slice(&[0, 0]);

    let attribute = builder.broken_attribute("SourceFile", body.len() as u32, &body);
    builder.class_attribute(&attribute);

    assert!(matches!(
        Class::parse(&builder.build()),
        Err(Error::AttributeLengthMismatch {
            expected: 4,
            consumed: 2,
            ..
        })
    ));
}

#[test]
fn attribute_length_past_the_end() {
    let mut builder = ClassBuilder::new();

    let source_file = builder.utf8_entry("Generated.java");
    let attribute = builder.broken_attribute("SourceFile", 0x1000, &source_file.to_be_bytes());
    builder.class_attribute(&attribute);

    assert!(matches!(
        Class::parse(&builder.build()),
        Err(Error::UnexpectedEof { needed: 0x1000, .. })
    ));
}

#[test]
fn zero_indices_become_none() {
    let mut builder = ClassBuilder::new();
    let inner = builder.class_entry("Generated$Inner");

    let mut inner_classes = Vec::new();
    push_u16(&mut inner_classes, 1);
    push_u16(&mut inner_classes, inner);
    push_u16(&mut inner_classes, 0);
    push_u16(&mut inner_classes, 0);
    push_u16(&mut inner_classes, 0x0008);

    let mut method_parameters = vec![1];
    push_u16(&mut method_parameters, 0);
    push_u16(&mut method_parameters, 0x8000);

    let mut code = Vec::new();
    push_u16(&mut code, 0);
    push_u16(&mut code, 1);
    code.extend_from_slice(&1u32.to_be_bytes());
    code.push(0xB1);
    push_u16(&mut code, 1);
    push_u16(&mut code, 0);
    push_u16(&mut code, 1);
    push_u16(&mut code, 0);
    push_u16(&mut code, 0);
    push_u16(&mut code, 0);

    let inner_classes = builder.attribute("InnerClasses", &inner_classes);
    let method_parameters = builder.attribute("MethodParameters", &method_parameters);
    let code = builder.attribute("Code", &code);

    builder.class_attribute(&inner_classes);
    builder.method(0x0000, "run", "(I)V", &[code, method_parameters]);

    let bytes = builder.build();
    let class = Class::parse(&bytes).unwrap();

    let AttributeInfo::InnerClasses { classes } = &class.attributes[0] else {
        panic!("expected InnerClasses");
    };
    assert!(classes[0].outer_class_info_index.is_none());
    assert!(classes[0].inner_name_index.is_none());

    let AttributeInfo::Code {
        exception_table, ..
    } = &class.methods[0].attributes[0]
    else {
        panic!("expected Code");
    };
    assert!(exception_table[0].catch_type.is_none());

    let AttributeInfo::MethodParameters { parameters } = &class.methods[0].attributes[1] else {
        panic!("expected MethodParameters");
    };
    assert!(parameters[0].name_index.is_none());
    assert!(
        parameters[0]
            .access_flags
            .contains(MethodParameterAccessFlags::MANDATED)
    );
}

fn stack_map_table(builder: &mut ClassBuilder, frames: &[u8], count: u16) -> Vec<u8> {
    let mut body = Vec::new();
    push_u16(&mut body, count);
    body.extend_from_slice(frames);

    builder.attribute("StackMapTable", &body)
}

#[test]
fn every_stack_map_frame_kind() {
    let mut builder = ClassBuilder::new();
    let object = builder.class_entry("java/lang/String");

    let mut frames = vec![7, 64 + 3, 1, 247];

    push_u16(&mut frames, 300);
    frames.push(7);
    push_u16(&mut frames, object);
    frames.push(248);
    push_u16(&mut frames, 1);
    frames.push(250);
    push_u16(&mut frames, 2);
    frames.push(251);
    push_u16(&mut frames, 400);
    frames.push(254);
    push_u16(&mut frames, 5);
    frames.push(0);
    frames.push(4);
    frames.push(8);
    push_u16(&mut frames, 12);
    frames.push(255);
    push_u16(&mut frames, 6);
    push_u16(&mut frames, 2);
    frames.push(6);
    frames.push(5);
    push_u16(&mut frames, 1);
    frames.push(3);

    let attribute = stack_map_table(&mut builder, &frames, 8);
    builder.class_attribute(&attribute);

    let bytes = builder.build();
    let class = Class::parse(&bytes).unwrap();

    let AttributeInfo::StackMapTable { entries } = &class.attributes[0] else {
        panic!("expected StackMapTable");
    };

    assert!(matches!(
        entries[0],
        StackMapFrame::Same { offset_delta: 7 }
    ));
    assert!(matches!(
        entries[1],
        StackMapFrame::SameLocals1StackItem {
            offset_delta: 3,
            stack: VerificationTypeInfo::Integer
        }
    ));
    assert!(matches!(
        entries[2],
        StackMapFrame::SameLocals1StackItemExtended {
            offset_delta: 300,
            stack: VerificationTypeInfo::Object { .. }
        }
    ));
    assert!(matches!(
        entries[3],
        StackMapFrame::Chop {
            offset_delta: 1,
            absent_locals: 3
        }
    ));
    assert!(matches!(
        entries[4],
        StackMapFrame::Chop {
            offset_delta: 2,
            absent_locals: 1
        }
    ));
    assert!(matches!(
        entries[5],
        StackMapFrame::SameExtended { offset_delta: 400 }
    ));

    let StackMapFrame::Append {
        offset_delta,
        locals,
    } = &entries[6]
    else {
        panic!("expected an Append frame");
    };
    assert_eq!(*offset_delta, 5);
    assert_eq!(locals.len(), 3);
    assert!(matches!(
        locals.as_slice(),
        [
            VerificationTypeInfo::Top,
            VerificationTypeInfo::Long,
            VerificationTypeInfo::Uninitialized { offset: 12 }
        ]
    ));

    let StackMapFrame::Full {
        offset_delta,
        locals,
        stack,
    } = &entries[7]
    else {
        panic!("expected a Full frame");
    };
    assert_eq!(*offset_delta, 6);
    assert!(matches!(
        locals.as_slice(),
        [
            VerificationTypeInfo::UninitializedThis,
            VerificationTypeInfo::Null
        ]
    ));
    assert!(matches!(stack.as_slice(), [VerificationTypeInfo::Double]));
}

#[test]
fn invalid_stack_map_tags() {
    for tag in [128u8, 200, 246] {
        let mut builder = ClassBuilder::new();
        let attribute = stack_map_table(&mut builder, &[tag], 1);
        builder.class_attribute(&attribute);

        let error = Class::parse(&builder.build()).unwrap_err();

        assert!(
            matches!(error, Error::InvalidStackMapFrameTag { tag: found } if found == tag),
            "frame tag {tag} should be rejected, got {error}"
        );
    }

    let mut builder = ClassBuilder::new();
    let attribute = stack_map_table(&mut builder, &[64, 9], 1);
    builder.class_attribute(&attribute);

    assert!(matches!(
        Class::parse(&builder.build()),
        Err(Error::InvalidVerificationTypeTag { tag: 9 })
    ));
}

#[test]
fn nested_element_values() {
    let mut builder = ClassBuilder::new();
    let annotation_type = builder.utf8_entry("LNestedMarker;");
    let name = builder.utf8_entry("value");
    let text = builder.utf8_entry("nested");
    let class_info = builder.utf8_entry("Ljava/lang/String;");

    let mut body = vec![b'['];
    push_u16(&mut body, 3);

    body.push(b's');
    push_u16(&mut body, text);

    body.push(b'c');
    push_u16(&mut body, class_info);

    body.push(b'@');
    push_u16(&mut body, annotation_type);
    push_u16(&mut body, 1);
    push_u16(&mut body, name);
    body.push(b's');
    push_u16(&mut body, text);

    let attribute = builder.attribute("AnnotationDefault", &body);
    builder.method(0x0401, "value", "()[Ljava/lang/Object;", &[attribute]);

    let bytes = builder.build();
    let class = Class::parse(&bytes).unwrap();

    let AttributeInfo::AnnotationDefault { default_value } = &class.methods[0].attributes[0] else {
        panic!("expected AnnotationDefault");
    };

    let ElementValue::Array { values } = default_value else {
        panic!("expected an array");
    };

    assert!(matches!(values[0], ElementValue::Const { tag: b's', .. }));
    assert!(matches!(values[1], ElementValue::Class { .. }));

    let ElementValue::Annotation { annotation } = &values[2] else {
        panic!("expected a nested annotation");
    };
    assert_eq!(annotation.element_value_pairs.len(), 1);
}

#[test]
fn invalid_element_value_tag() {
    for tag in [b'x', b'A', 0] {
        let mut builder = ClassBuilder::new();
        let attribute = builder.attribute("AnnotationDefault", &[tag]);
        builder.method(0x0401, "value", "()I", &[attribute]);

        let error = Class::parse(&builder.build()).unwrap_err();

        assert!(
            matches!(error, Error::InvalidElementValueTag { tag: found } if found == tag),
            "element value tag {tag} should be rejected, got {error}"
        );
    }
}

#[test]
fn invalid_type_annotation_target() {
    for target_type in [0x02u8, 0x18, 0x4C, 0xFF] {
        let mut builder = ClassBuilder::new();

        let mut body = Vec::new();
        push_u16(&mut body, 1);
        body.push(target_type);

        let attribute = builder.attribute("RuntimeVisibleTypeAnnotations", &body);
        builder.class_attribute(&attribute);

        let error = Class::parse(&builder.build()).unwrap_err();

        assert!(
            matches!(error, Error::InvalidTypeAnnotationTarget { target_type: found } if found == target_type),
            "target type {target_type:#04X} should be rejected, got {error}"
        );
    }
}

#[test]
fn trailing_bytes() {
    let mut bytes = fixture("Minimal.class");
    bytes.extend_from_slice(&[0, 0, 0]);

    assert!(matches!(
        Class::parse(&bytes),
        Err(Error::TrailingBytes { count: 3 })
    ));

    let mut cursor = Cursor::new(&bytes);
    let class = Class::try_read(&mut cursor).unwrap();

    assert_eq!(class.name().unwrap(), "Minimal");
    assert_eq!(cursor.remaining(), [0, 0, 0]);
}

#[test]
fn truncation_is_always_an_error() {
    let bytes = fixture("Sample.class");

    for length in 0..bytes.len() {
        let error = Class::parse(&bytes[..length])
            .err()
            .unwrap_or_else(|| panic!("a class truncated to {length} bytes should not parse"));

        assert!(
            !matches!(error, Error::TrailingBytes { .. }),
            "truncating to {length} bytes reported trailing bytes"
        );
    }
}

#[test]
fn single_byte_corruption_never_panics() {
    for name in ["Minimal.class", "Colors.class", "Annotated.class"] {
        let original = fixture(name);

        for index in 0..original.len() {
            for mask in [0x01, 0x80, 0xFF] {
                let mut bytes = original.clone();
                bytes[index] ^= mask;

                if let Ok(class) = Class::parse(&bytes) {
                    let _ = class.name();

                    for (index, entry) in class.constant_pool.iter() {
                        let _ = (index, entry.kind(), entry.slot_width());
                    }

                    let _ = format!("{class:?}");
                }
            }
        }
    }
}

#[test]
fn invalid_cesu8_is_reported_on_decoding() {
    let mut builder = ClassBuilder::new();

    let broken = builder.utf8_bytes_entry(&[0x80, 0x41]);
    builder.this_class = builder.reference_entry(7, broken, None);

    let bytes = builder.build();

    let class = Class::parse(&bytes).unwrap();

    let name = class.constant_pool.utf8(broken).unwrap();
    assert_eq!(name.as_bytes(), [0x80, 0x41]);
    assert!(matches!(name.decode(), Err(Error::InvalidCesu8(_))));
    assert!(matches!(class.name(), Err(Error::InvalidCesu8(_))));

    assert!(format!("{name:?}").contains("invalid cesu-8"));
    assert_eq!(format!("{name}"), "<invalid cesu-8>");
}

#[test]
fn errors_describe_themselves() {
    use std::error::Error as _;

    let mut builder = ClassBuilder::new();
    builder.major_version = 99;

    let error = Class::parse(&builder.build()).unwrap_err();
    let message = error.to_string();

    assert!(message.contains("99"), "{message}");
    assert!(message.contains("45..=52"), "{message}");
    assert!(error.source().is_none());

    let mut builder = ClassBuilder::new();
    let broken = builder.utf8_bytes_entry(&[0xC0]);
    builder.this_class = builder.reference_entry(7, broken, None);

    let bytes = builder.build();
    let error = Class::parse(&bytes).unwrap().name().unwrap_err();

    assert!(
        error.source().is_some(),
        "InvalidCesu8 should keep its cause"
    );
    assert!(!error.to_string().is_empty());
}
