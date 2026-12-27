use std::{
    cmp::{max, min},
    collections::{HashMap, HashSet},
    fmt::Debug,
    hash::Hash,
};

use hash_histogram::HashHistogram;
use serde::{Deserialize, Serialize, de::DeserializeOwned};

pub trait Example {
    type Feature: Clone + Debug + Eq + PartialEq + Hash + Serialize + DeserializeOwned;
    type FeatureValue: Clone + Debug + Eq + PartialEq + Hash + Serialize + DeserializeOwned;

    fn value_of(&self, feature: &Self::Feature) -> Self::FeatureValue;
    fn feature_values(&self) -> Vec<(Self::Feature, Self::FeatureValue)>;
    fn feature_test(&self, testee: &Self::Feature, baseline: &Self::FeatureValue) -> bool;
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(bound(
    serialize = "X::Feature: Serialize, X::FeatureValue: Serialize",
    deserialize = "X::Feature: DeserializeOwned, X::FeatureValue: DeserializeOwned"
))]
enum TreeNode<X: Example> {
    Leaf(String),
    Interior(X::Feature, X::FeatureValue, usize, usize),
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(bound(
    serialize = "X::Feature: Serialize, X::FeatureValue: Serialize",
    deserialize = "X::Feature: DeserializeOwned, X::FeatureValue: DeserializeOwned"
))]
pub struct DecisionTree<X: Example> {
    nodes: Vec<TreeNode<X>>,
    root: usize,
    leaves: HashMap<String, usize>,
}

impl<X: Example> DecisionTree<X> {
    pub fn classify(&self, example: &X) -> String {
        self.classify_help(example, self.root)
    }

    pub fn classification_trail(
        &self,
        example: &X,
    ) -> (String, HashMap<X::Feature, X::FeatureValue>) {
        let mut trail = HashMap::new();
        let label = self.trail_help(example, self.root, &mut trail);
        (label, trail)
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

    fn trail_help(
        &self,
        example: &X,
        node: usize,
        trail: &mut HashMap<X::Feature, X::FeatureValue>,
    ) -> String {
        match &self.nodes[node] {
            TreeNode::Leaf(label) => label.clone(),
            TreeNode::Interior(f, v, left, right) => {
                trail.insert(f.clone(), example.value_of(f));
                let node = if example.feature_test(f, v) {
                    *left
                } else {
                    *right
                };
                self.trail_help(example, node, trail)
            }
        }
    }

    pub fn size(&self) -> usize {
        self.size_help(self.root)
    }

    fn size_help(&self, node: usize) -> usize {
        match self.nodes[node] {
            TreeNode::Leaf(_) => 1,
            TreeNode::Interior(_, _, left, right) => {
                1 + self.size_help(left) + self.size_help(right)
            }
        }
    }

    pub fn min_max_height(&self) -> (usize, usize) {
        self.mmheight_help(self.root)
    }

    fn mmheight_help(&self, node: usize) -> (usize, usize) {
        match self.nodes[node] {
            TreeNode::Leaf(_) => (0, 0),
            TreeNode::Interior(_, _, left, right) => {
                let (lh_min, lh_max) = self.mmheight_help(left);
                let (rh_min, rh_max) = self.mmheight_help(right);
                (1 + min(lh_min, rh_min), 1 + max(lh_max, rh_max))
            }
        }
    }

    pub fn num_correct(&self, data: &Vec<(X, String)>) -> usize {
        data.iter()
            .filter(|(ex, label)| &self.classify(ex) == label)
            .count()
    }

    pub fn train(data: &Vec<(X, String)>) -> Self {
        let mut result = Self {
            nodes: vec![],
            root: 0,
            leaves: HashMap::new(),
        };
        result.root = result.build(data, (0..data.len()).collect());
        result
    }

    fn add_node(&mut self, node: TreeNode<X>) -> usize {
        let i = self.nodes.len();
        self.nodes.push(node);
        i
    }

    fn add_leaf(&mut self, label: &str) -> usize {
        match self.leaves.get(label) {
            Some(i) => *i,
            None => {
                let result = self.add_node(TreeNode::Leaf(label.to_string()));
                self.leaves.insert(label.to_string(), result);
                result
            }
        }
    }

    fn build(&mut self, data: &Vec<(X, String)>, indices: HashSet<usize>) -> usize {
        let label_counts = label_counts(data);
        match label_counts.len() {
            0 => panic!("No data!"),
            1 => self.add_leaf(label_counts.iter().next().unwrap().0),
            _ => {
                let parent_gini = label_counts.gini();
                let best = SplitInfo::best_split(parent_gini, data, &indices);
                if best.label_passing.total_count() == 0 {
                    self.add_leaf(&best.label_failing.mode().unwrap())
                } else if best.label_failing.total_count() == 0 {
                    self.add_leaf(&best.label_passing.mode().unwrap())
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
    use crate::decision_tree::{DecisionTree, Example};

    impl<const SIZE: usize> Example for [bool; SIZE] {
        type Feature = usize;

        type FeatureValue = bool;

        fn feature_values(&self) -> Vec<(Self::Feature, Self::FeatureValue)> {
            self.iter().copied().enumerate().collect()
        }

        fn feature_test(&self, testee: &Self::Feature, baseline: &Self::FeatureValue) -> bool {
            &self[*testee] == baseline
        }

        fn value_of(&self, feature: &Self::Feature) -> Self::FeatureValue {
            self[*feature]
        }
    }

    fn simple_data() -> Vec<([bool; 2], String)> {
        [
            ([true, true], "a"),
            ([true, false], "b"),
            ([false, true], "b"),
            ([false, false], "a"),
        ]
        .iter()
        .map(|(x, l)| (*x, l.to_string()))
        .collect()
    }

    #[test]
    fn simple_test() {
        let data = simple_data();
        let tree = DecisionTree::train(&data);
        assert_eq!(tree.num_correct(&data), data.len());
        println!("{tree:?}");
    }

    #[test]
    fn trail_test() {
        let data = simple_data();
        let tree = DecisionTree::train(&data);
        for (example, _) in data.iter() {
            let trail = tree.classification_trail(example);
            println!("{example:?}; {trail:?}");
        }
    }
}
