//! Exercise each prepared host call with the same operands in both adapters.
use super::{Adapter, NativeInput::*};

#[test]
fn every_input_preserves_binary64_addition() {
    let smallest = f64::from_bits(1);
    for input in [
        Mir,
        MirReuse,
        Ssa,
        SsaReuse,
        SsaConstFoldV1,
        SsaConstFoldV1Reuse,
        SsaCopyElimV1,
        SsaCopyElimV1Reuse,
        SsaSccpV1,
        SsaSccpV1Reuse,
        SsaLicmV1,
        SsaLicmV1Reuse,
    ] {
        let adapter = Adapter::with_input(input).unwrap_or_else(|e| panic!("{input:?}: {e}"));
        for (lhs, rhs) in [
            (-0.0, -0.0),
            (0.0, -0.0),
            (-12.5, 3.25),
            (9_007_199_254_740_992.0, 1.0),
            (smallest, smallest),
            (f64::MIN_POSITIVE, -smallest),
            (f64::MAX, f64::MAX),
            (f64::NEG_INFINITY, 1.0),
            (f64::INFINITY, f64::NEG_INFINITY),
            (f64::NAN, 1.0),
            (1.0, f64::NAN),
        ] {
            let value = adapter
                .add_scalar_f64(lhs, rhs)
                .unwrap_or_else(|e| panic!("{input:?}: {lhs:?} + {rhs:?}: {e}"));
            let expected = lhs + rhs;
            // NaN payloads may differ. Compare every other result bit for bit, including signed zero.
            if expected.is_nan() {
                assert!(
                    value.is_nan(),
                    "{input:?}: {lhs:?} + {rhs:?} gave {value:?}"
                );
            } else {
                assert_eq!(
                    value.to_bits(),
                    expected.to_bits(),
                    "{input:?}: {lhs:?} + {rhs:?}"
                );
            }
        }
    }
}
