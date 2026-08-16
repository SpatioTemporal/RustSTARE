use stare_index::aggregation::{deduplicate_and_sort, union, intersection, difference};

#[test]
fn deduplicate_and_sort_empty() {
    let input: Vec<u64> = vec![];
    let result = deduplicate_and_sort(&input);
    assert_eq!(result, vec![]);
}

#[test]
fn deduplicate_and_sort_single_element() {
    let input = vec![42];
    let result = deduplicate_and_sort(&input);
    assert_eq!(result, vec![42]);
}

#[test]
fn deduplicate_and_sort_with_duplicates() {
    let input = vec![3, 1, 2, 1, 3];
    let result = deduplicate_and_sort(&input);
    assert_eq!(result, vec![1, 2, 3]);
}

#[test]
fn deduplicate_and_sort_already_sorted() {
    let input = vec![1, 2, 3, 4, 5];
    let result = deduplicate_and_sort(&input);
    assert_eq!(result, vec![1, 2, 3, 4, 5]);
}

#[test]
fn deduplicate_and_sort_reverse_sorted() {
    let input = vec![5, 4, 3, 2, 1];
    let result = deduplicate_and_sort(&input);
    assert_eq!(result, vec![1, 2, 3, 4, 5]);
}

#[test]
fn union_empty_input() {
    let result = union(&[]);
    assert_eq!(result, vec![]);
}

#[test]
fn union_single_empty_set() {
    let empty: Vec<u64> = vec![];
    let result = union(&[&empty]);
    assert_eq!(result, vec![]);
}

#[test]
fn union_single_set() {
    let a = vec![1, 2, 3];
    let result = union(&[&a]);
    assert_eq!(result, vec![1, 2, 3]);
}

#[test]
fn union_disjoint_sets() {
    let a = vec![1, 2];
    let b = vec![3, 4];
    let result = union(&[&a, &b]);
    assert_eq!(result, vec![1, 2, 3, 4]);
}

#[test]
fn union_overlapping_sets() {
    let a = vec![1, 2, 3];
    let b = vec![2, 3, 4];
    let result = union(&[&a, &b]);
    assert_eq!(result, vec![1, 2, 3, 4]);
}

#[test]
fn union_three_sets_with_overlaps() {
    let a = vec![1, 2];
    let b = vec![2, 3];
    let c = vec![3, 4];
    let result = union(&[&a, &b, &c]);
    assert_eq!(result, vec![1, 2, 3, 4]);
}

#[test]
fn union_with_duplicates_in_input() {
    let a = vec![1, 1, 2];
    let b = vec![2, 2, 3];
    let result = union(&[&a, &b]);
    assert_eq!(result, vec![1, 2, 3]);
}

#[test]
fn intersection_empty_input() {
    let result = intersection(&[]);
    assert!(result.is_err());
    assert_eq!(result.unwrap_err(), "intersection requires at least one set");
}

#[test]
fn intersection_single_set() {
    let a = vec![1, 2, 3];
    let result = intersection(&[&a]).unwrap();
    assert_eq!(result, vec![1, 2, 3]);
}

#[test]
fn intersection_identical_sets() {
    let a = vec![1, 2, 3];
    let b = vec![1, 2, 3];
    let result = intersection(&[&a, &b]).unwrap();
    assert_eq!(result, vec![1, 2, 3]);
}

#[test]
fn intersection_partial_overlap() {
    let a = vec![1, 2, 3];
    let b = vec![2, 3, 4];
    let result = intersection(&[&a, &b]).unwrap();
    assert_eq!(result, vec![2, 3]);
}

#[test]
fn intersection_no_overlap() {
    let a = vec![1, 2];
    let b = vec![3, 4];
    let result = intersection(&[&a, &b]).unwrap();
    assert_eq!(result, vec![]);
}

#[test]
fn intersection_three_sets() {
    let a = vec![1, 2, 3, 4];
    let b = vec![2, 3, 4, 5];
    let c = vec![2, 3, 5, 6];
    let result = intersection(&[&a, &b, &c]).unwrap();
    assert_eq!(result, vec![2, 3]);
}

#[test]
fn intersection_with_duplicates() {
    let a = vec![1, 1, 2, 3];
    let b = vec![2, 2, 3, 4];
    let result = intersection(&[&a, &b]).unwrap();
    assert_eq!(result, vec![2, 3]);
}

#[test]
fn difference_empty_base() {
    let a: Vec<u64> = vec![];
    let b = vec![1, 2];
    let result = difference(&a, &b);
    assert_eq!(result, vec![]);
}

#[test]
fn difference_empty_subtract() {
    let a = vec![1, 2, 3];
    let b: Vec<u64> = vec![];
    let result = difference(&a, &b);
    assert_eq!(result, vec![1, 2, 3]);
}

#[test]
fn difference_both_empty() {
    let a: Vec<u64> = vec![];
    let b: Vec<u64> = vec![];
    let result = difference(&a, &b);
    assert_eq!(result, vec![]);
}

#[test]
fn difference_no_overlap() {
    let a = vec![1, 2, 3];
    let b = vec![4, 5];
    let result = difference(&a, &b);
    assert_eq!(result, vec![1, 2, 3]);
}

#[test]
fn difference_full_overlap() {
    let a = vec![1, 2, 3];
    let b = vec![1, 2, 3];
    let result = difference(&a, &b);
    assert_eq!(result, vec![]);
}

#[test]
fn difference_partial_overlap() {
    let a = vec![1, 2, 3, 4];
    let b = vec![2, 4];
    let result = difference(&a, &b);
    assert_eq!(result, vec![1, 3]);
}

#[test]
fn difference_with_duplicates() {
    let a = vec![1, 1, 2, 3];
    let b = vec![2, 2];
    let result = difference(&a, &b);
    assert_eq!(result, vec![1, 3]);
}

#[test]
fn difference_b_larger_than_a() {
    let a = vec![1];
    let b = vec![1, 2, 3, 4, 5];
    let result = difference(&a, &b);
    assert_eq!(result, vec![]);
}

// Property tests
#[test]
fn union_is_commutative() {
    let a = vec![1, 2, 3];
    let b = vec![2, 3, 4];
    let ab = union(&[&a, &b]);
    let ba = union(&[&b, &a]);
    assert_eq!(ab, ba);
}

#[test]
fn union_is_associative() {
    let a = vec![1, 2];
    let b = vec![2, 3];
    let c = vec![3, 4];
    
    // (a ∪ b) ∪ c
    let ab = union(&[&a, &b]);
    let ab_c = union(&[&ab, &c]);
    
    // a ∪ (b ∪ c)
    let bc = union(&[&b, &c]);
    let a_bc = union(&[&a, &bc]);
    
    assert_eq!(ab_c, a_bc);
}

#[test]
fn intersection_is_idempotent() {
    let a = vec![1, 2, 3];
    let result = intersection(&[&a, &a]).unwrap();
    assert_eq!(result, a);
}

#[test]
fn difference_with_self_is_empty() {
    let a = vec![1, 2, 3, 4];
    let result = difference(&a, &a);
    assert_eq!(result, vec![]);
}

#[test]
fn difference_and_intersection_partition_union() {
    let a = vec![1, 2, 3, 4];
    let b = vec![3, 4, 5, 6];
    
    let diff_ab = difference(&a, &b);  // [1, 2]
    let inter_ab = intersection(&[&a, &b]).unwrap();  // [3, 4]
    let mut combined = diff_ab.clone();
    combined.extend(&inter_ab);
    let combined = deduplicate_and_sort(&combined);
    
    assert_eq!(combined, a);
}

#[test]
fn output_always_sorted() {
    let sets = [vec![3, 1, 4, 1, 5], vec![9, 2, 6], vec![5, 3, 5]];
    let refs: Vec<&[u64]> = sets.iter().map(|v| v.as_slice()).collect();
    let result = union(&refs);
    
    for i in 0..result.len() - 1 {
        assert!(result[i] <= result[i + 1]);
    }
}

#[test]
fn output_always_deduplicated() {
    let sets = [vec![1, 1, 2, 2, 3], vec![3, 3, 4]];
    let refs: Vec<&[u64]> = sets.iter().map(|v| v.as_slice()).collect();
    let result = union(&refs);
    
    for i in 0..result.len() - 1 {
        assert_ne!(result[i], result[i + 1], "Found duplicate SIDs in output");
    }
}


#[test]
fn deduplicate_and_sort_handles_extreme_values() {
    let input = vec![u64::MAX, 0, u64::MAX, 1, 0];
    let result = deduplicate_and_sort(&input);
    assert_eq!(result, vec![0, 1, u64::MAX]);
}

#[test]
fn union_handles_extreme_values() {
    let a = vec![u64::MAX, 0];
    let b = vec![1, u64::MAX - 1, 0];
    let result = union(&[&a, &b]);
    assert_eq!(result, vec![0, 1, u64::MAX - 1, u64::MAX]);
}

#[test]
fn intersection_with_empty_member_set_is_empty() {
    let a = vec![1, 2, 3];
    let empty: Vec<u64> = vec![];
    let result = intersection(&[&a, &empty]).unwrap();
    assert_eq!(result, vec![]);
}

#[test]
fn difference_removes_duplicates_from_base() {
    let a = vec![7, 7, 7, 8, 8, 9];
    let b = vec![9];
    let result = difference(&a, &b);
    assert_eq!(result, vec![7, 8]);
}

#[test]
fn union_with_empty_set_preserves_original_set() {
    let a = vec![5, 1, 3, 3];
    let empty: Vec<u64> = vec![];
    let result = union(&[&a, &empty]);
    assert_eq!(result, deduplicate_and_sort(&a));
}

#[test]
fn intersection_is_commutative() {
    let a = vec![1, 2, 3, 4];
    let b = vec![3, 4, 5, 6];
    let ab = intersection(&[&a, &b]).unwrap();
    let ba = intersection(&[&b, &a]).unwrap();
    assert_eq!(ab, ba);
}

#[test]
fn valid_inputs_do_not_panic() {
    fn lcg(seed: &mut u64) -> u64 {
        *seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        *seed
    }

    let mut seed = 0xDEADBEEFCAFEBABEu64;

    for _ in 0..128 {
        let len_a = (lcg(&mut seed) % 16) as usize;
        let len_b = (lcg(&mut seed) % 16) as usize;
        let len_c = (lcg(&mut seed) % 16) as usize;

        let a: Vec<u64> = (0..len_a).map(|_| lcg(&mut seed) % 32).collect();
        let b: Vec<u64> = (0..len_b).map(|_| lcg(&mut seed) % 32).collect();
        let c: Vec<u64> = (0..len_c).map(|_| lcg(&mut seed) % 32).collect();

        let run = std::panic::catch_unwind(|| {
            let _ = deduplicate_and_sort(&a);
            let _ = union(&[&a, &b, &c]);
            let _ = intersection(&[&a, &b, &c]).unwrap();
            let _ = difference(&a, &b);
        });

        assert!(run.is_ok(), "set operations panicked on valid input: a={a:?} b={b:?} c={c:?}");
    }
}
