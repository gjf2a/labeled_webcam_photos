use std::{
    collections::{HashMap, HashSet},
    fmt::Debug,
    hash::Hash,
};

use hash_histogram::HashHistogram;

pub trait Example {
    type Feature: Clone + Eq + PartialEq + Hash + Debug;
    type FeatureValue: Clone + Eq + PartialEq + Debug + Hash;

    fn feature_values(&self) -> Vec<(Self::Feature, Self::FeatureValue)>;
    fn feature_test(&self, testee: &Self::Feature, baseline: &Self::FeatureValue) -> bool;
}

#[derive(Clone)]
enum TreeNode<X: Example> {
    Leaf(String),
    Interior(X::Feature, X::FeatureValue, usize, usize),
}

#[derive(Clone)]
pub struct DecisionTree<X: Example> {
    nodes: Vec<TreeNode<X>>,
    root: usize,
}

impl<X: Example> DecisionTree<X> {
    pub fn classify(&self, example: &X) -> String {
        self.classify_help(example, self.root)
    }

    fn classify_help(&self, example: &X, node: usize) -> String {
        match &self.nodes[node] {
            TreeNode::Leaf(label) => label.clone(),
            TreeNode::Interior(f, v, left, right) => self.classify_help(
                example,
                if example.feature_test(f, v) {
                    *left
                } else {
                    *right
                },
            ),
        }
    }

    pub fn num_correct(&self, data: &Vec<(X, String)>) -> usize {
        data.iter().filter(|(ex, label)| &self.classify(ex) == label).count()
    }

    pub fn train(data: &Vec<(X, String)>) -> Self {
        let mut result = Self {
            nodes: vec![],
            root: 0,
        };
        result.root = result.build(data, (0..data.len()).collect());
        result
    }

    fn add_node(&mut self, node: TreeNode<X>) -> usize {
        let i = self.nodes.len();
        self.nodes.push(node);
        i
    }

    fn build(&mut self, data: &Vec<(X, String)>, indices: HashSet<usize>) -> usize {
        let label_counts = label_counts(data);
        match label_counts.len() {
            0 => panic!("No data!"),
            1 => self.add_node(TreeNode::Leaf(
                label_counts.iter().next().unwrap().0.clone(),
            )),
            _ => {
                let parent_gini = label_counts.gini();
                let best = SplitInfo::best_split(parent_gini, data, &indices);
                if best.label_passing.total_count() == 0 {
                    self.add_node(TreeNode::Leaf(best.label_failing.mode().unwrap()))
                } else if best.label_failing.total_count() == 0 {
                    self.add_node(TreeNode::Leaf(best.label_passing.mode().unwrap()))
                } else {
                    let left = self.build(data, best.indices_passing);
                    let right = self.build(data, best.indices_failing);
                    self.add_node(TreeNode::Interior(
                        best.best_feature,
                        best.best_value,
                        left,
                        right,
                    ))
                }
            }
        }
    }
}

struct SplitInfo<X: Example> {
    best_feature: X::Feature,
    best_value: X::FeatureValue,
    label_passing: HashHistogram<String, usize>,
    indices_passing: HashSet<usize>,
    label_failing: HashHistogram<String, usize>,
    indices_failing: HashSet<usize>,
}

impl<X: Example> SplitInfo<X> {
    fn new(feature: X::Feature, feature_value: X::FeatureValue) -> Self {
        Self {
            best_feature: feature,
            best_value: feature_value,
            label_failing: HashHistogram::default(),
            label_passing: HashHistogram::default(),
            indices_failing: HashSet::default(),
            indices_passing: HashSet::default(),
        }
    }

    fn best_split(parent_gini: f64, data: &Vec<(X, String)>, indices: &HashSet<usize>) -> Self {
        let mut best_split = None;
        for (f, values) in feature_values(data, &indices).iter() {
            for v in values.iter() {
                let mut split = Self::new(f.clone(), v.clone());
                for i in indices.iter() {
                    let (ex, label) = &data[*i];
                    if ex.feature_test(f, v) {
                        split.label_passing.bump(label);
                        split.indices_passing.insert(*i);
                    } else {
                        split.label_failing.bump(label);
                        split.indices_failing.insert(*i);
                    }
                }
                let gain = parent_gini - (split.label_passing.gini() + split.label_failing.gini());
                if best_split.as_ref().map_or(true, |(best, _)| gain > *best) {
                    best_split = Some((gain, split));
                }
            }
        }
        best_split.unwrap().1
    }
}

fn label_counts<X: Example>(data: &Vec<(X, String)>) -> HashHistogram<String, usize> {
    data.iter().map(|(_, s)| s).collect()
}

fn feature_values<X: Example>(
    data: &Vec<(X, String)>,
    indices: &HashSet<usize>,
) -> HashMap<X::Feature, HashSet<X::FeatureValue>> {
    let mut result = HashMap::new();
    for (_, (ex, _)) in data.iter().enumerate().filter(|(i, _)| indices.contains(i)) {
        for (f, fv) in ex.feature_values() {
            match result.get_mut(&f) {
                None => {
                    let mut v = HashSet::new();
                    v.insert(fv.clone());
                    result.insert(f.clone(), v);
                }
                Some(values) => {
                    values.insert(fv.clone());
                }
            }
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

use crate::decision_tree::{DecisionTree, Example};

    struct Simple1<const SIZE: usize> {
        values: [bool; SIZE],
    }

    impl<const SIZE: usize> Simple1<SIZE> {
        fn new(values: [bool; SIZE]) -> Self {
            Self {values}
        }
    }

    impl<const SIZE: usize> Example for Simple1<SIZE> {
        type Feature = usize;
    
        type FeatureValue = bool;
    
        fn feature_values(&self) -> Vec<(Self::Feature, Self::FeatureValue)> {
            self.values.iter().copied().enumerate().collect()
        }
    
        fn feature_test(&self, testee: &Self::Feature, baseline: &Self::FeatureValue) -> bool {
            &self.values[*testee] == baseline
        }
    }

    #[test]
    fn test1() {
        let data = [([true, true], "a"), ([true, false], "b"), ([false, true], "b"), ([false, false], "a")].iter().map(|(x, l)| (Simple1::new(*x), l.to_string())).collect::<Vec<_>>();
        let tree = DecisionTree::train(&data);
        assert_eq!(tree.num_correct(&data), data.len());
    }
    
    struct Simple2 {
        feature2value: HashMap<usize,bool>
    }

    impl Example for Simple2 {
        type Feature = usize;
    
        type FeatureValue = bool;
    
        fn feature_values(&self) -> Vec<(Self::Feature, Self::FeatureValue)> {
            self.feature2value.iter().map(|(a, b)| (*a, *b)).collect()
        }
    
        fn feature_test(&self, testee: &Self::Feature, baseline: &Self::FeatureValue) -> bool {
            self.feature2value.get(testee).map_or(false, |v| v == baseline)
        }
    }


}