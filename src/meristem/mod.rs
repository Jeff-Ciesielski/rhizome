use std::collections::HashMap;
use async_trait::async_trait;
// Rhizome Behavior Tree Library
//
/// Enum for all node types to enable async trait object usage
pub enum NodeEnum<B: Blackboard> {
    Action(ActionNode<B>),
    Selector(SelectorNode<B>),
    Sequence(SequenceNode<B>),
    Inverter(InverterNode<B>),
    Retry(RetryNode<B>),
    Timeout(TimeoutNode<B>),
    Subtree(SubtreeNode<B>),
}

// for type-safe data access patterns.
#[async_trait]
impl<B: Blackboard> Node<B> for NodeEnum<B> {
    async fn tick(&mut self, blackboard: std::sync::Arc<std::sync::Mutex<B>>) -> NodeResult {
        match self {
            NodeEnum::Action(n) => n.tick(blackboard).await,
            NodeEnum::Selector(n) => n.tick(blackboard).await,
            NodeEnum::Sequence(n) => n.tick(blackboard).await,
            NodeEnum::Inverter(n) => n.tick(blackboard).await,
            NodeEnum::Retry(n) => n.tick(blackboard).await,
            NodeEnum::Timeout(n) => n.tick(blackboard).await,
            NodeEnum::Subtree(n) => n.tick(blackboard).await,
        }
    }

    fn name(&self) -> &str {
        match self {
            NodeEnum::Action(n) => n.name(),
            NodeEnum::Selector(n) => n.name(),
            NodeEnum::Sequence(n) => n.name(),
            NodeEnum::Inverter(n) => n.name(),
            NodeEnum::Retry(n) => n.name(),
            NodeEnum::Timeout(n) => n.name(),
            NodeEnum::Subtree(n) => n.name(),
        }
    }
}

use std::future::Future;
use std::pin::Pin;
use std::time::{Duration, Instant};

/// Result type for behavior tree node execution
pub type NodeResult = Result<NodeStatus, Box<dyn std::error::Error + Send + Sync>>;

/// Execution status of a behavior tree node
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NodeStatus {
    Success,
    Failure,
    Running,
}

/// Marker trait for types that can serve as blackboards
pub trait Blackboard: Send + Sync {}

/// Core trait for behavior tree nodes
#[async_trait]
pub trait Node<B: Blackboard>: Send + Sync {
    /// Execute this node with the given blackboard (Arc<Mutex<B>>)
    async fn tick(&mut self, blackboard: std::sync::Arc<std::sync::Mutex<B>>) -> NodeResult;

    /// Get a human-readable name for this node (for debugging)
    fn name(&self) -> &str {
        "Node"
    }
}

/// Main behavior tree structure
pub struct BehaviorTree<B: Blackboard> {
    root: NodeEnum<B>,
    name: Option<&'static str>,
}

impl<B: Blackboard> BehaviorTree<B> {
    pub fn to_mermaid(&self) -> String {
        use std::collections::HashMap;
        let mut lines = vec!["flowchart TD".to_string()];
        let mut id_counter = 1;
        let mut node_ids = HashMap::new();
        self.root._to_mermaid(&mut lines, &mut id_counter, &mut node_ids, None);
        lines.join("\n")
    }
}

impl<B: Blackboard> NodeEnum<B> {
    fn _to_mermaid(
        &self,
        lines: &mut Vec<String>,
        id_counter: &mut usize,
        node_ids: &mut std::collections::HashMap<*const (), usize>,
        parent: Option<usize>,
    ) {
        // Use pointer address for node identity
        let ptr = self as *const _ as *const ();
        let my_id = *id_counter;
        node_ids.insert(ptr, my_id);
        *id_counter += 1;
        let (label, children): (String, Vec<&NodeEnum<B>>);
        match self {
            NodeEnum::Selector(n) => {
                label = format!("Selector<br/>{}", n.name());
                children = n.children.iter().map(|c| c.as_ref()).collect();
            }
            NodeEnum::Sequence(n) => {
                label = format!("Sequence<br/>{}", n.name());
                children = n.children.iter().map(|c| c.as_ref()).collect();
            }
            NodeEnum::Action(n) => {
                label = format!("ACTION<br/>{}", n.name());
                children = vec![];
            }
            NodeEnum::Inverter(n) => {
                label = format!("Decor<br/>Inverter");
                children = vec![n.child.as_ref()];
            }
            NodeEnum::Retry(n) => {
                label = format!("Decor<br/>Retry({})", n.max_attempts);
                children = vec![n.child.as_ref()];
            }
            NodeEnum::Timeout(n) => {
                label = format!("Decor<br/>Timeout({:?})", n.duration);
                children = vec![n.child.as_ref()];
            }
            NodeEnum::Subtree(n) => {
                label = format!("Subtree<br/>{}", n.label);
                children = vec![&n.subtree.root];
            }
        }
        lines.push(format!("  N{}[\"{}\"]", my_id, label));
        if let Some(parent_id) = parent {
            lines.push(format!("  N{} --> N{}", parent_id, my_id));
        }
        for child in children {
            child._to_mermaid(lines, id_counter, node_ids, Some(my_id));
        }
    }
}

impl<B: Blackboard> BehaviorTree<B> {
    pub fn new(root: NodeEnum<B>) -> Self {
        Self { root, name: None }
    }
    pub fn with_name(root: NodeEnum<B>, name: &'static str) -> Self {
        Self { root, name: Some(name) }
    }

    pub async fn tick(&mut self, blackboard: std::sync::Arc<std::sync::Mutex<B>>) -> NodeResult {
        self.root.tick(blackboard).await
    }
}

// ============================================================================
// COMPOSITE NODES
// ============================================================================

/// Selector node - succeeds when first child succeeds
pub struct SelectorNode<B: Blackboard> {
    children: Vec<Box<NodeEnum<B>>>,
    current_child: usize,
}

impl<B: Blackboard> SelectorNode<B> {
    pub fn new(children: Vec<Box<NodeEnum<B>>>) -> Self {
        Self {
            children,
            current_child: 0,
        }
    }
}

#[async_trait]
impl<B: Blackboard> Node<B> for SelectorNode<B> {
    async fn tick(&mut self, blackboard: std::sync::Arc<std::sync::Mutex<B>>) -> NodeResult {
        Box::pin(async move {
            while self.current_child < self.children.len() {
                match self.children[self.current_child]
                    .tick(blackboard.clone())
                    .await?
                {
                    NodeStatus::Success => {
                        self.current_child = 0;
                        return Ok(NodeStatus::Success);
                    }
                    NodeStatus::Running => {
                        return Ok(NodeStatus::Running);
                    }
                    NodeStatus::Failure => {
                        self.current_child += 1;
                    }
                }
            }
            self.current_child = 0;
            Ok(NodeStatus::Failure)
        })
        .await
    }

    fn name(&self) -> &str {
        "Selector"
    }
}

/// Sequence node - succeeds when all children succeed
pub struct SequenceNode<B: Blackboard> {
    children: Vec<Box<NodeEnum<B>>>,
    current_child: usize,
}

impl<B: Blackboard> SequenceNode<B> {
    pub fn new(children: Vec<Box<NodeEnum<B>>>) -> Self {
        Self {
            children,
            current_child: 0,
        }
    }
}

#[async_trait]
impl<B: Blackboard> Node<B> for SequenceNode<B> {
    async fn tick(&mut self, blackboard: std::sync::Arc<std::sync::Mutex<B>>) -> NodeResult {
        Box::pin(async move {
            while self.current_child < self.children.len() {
                match self.children[self.current_child]
                    .tick(blackboard.clone())
                    .await?
                {
                    NodeStatus::Success => {
                        self.current_child += 1;
                    }
                    NodeStatus::Running => {
                        return Ok(NodeStatus::Running);
                    }
                    NodeStatus::Failure => {
                        self.current_child = 0;
                        return Ok(NodeStatus::Failure);
                    }
                }
            }
            self.current_child = 0;
            Ok(NodeStatus::Success)
        })
        .await
    }

    fn name(&self) -> &str {
        "Sequence"
    }
}

// ============================================================================
// ACTION NODE
// ============================================================================

/// Action node - wraps user functions
pub struct ActionNode<B: Blackboard> {
    action_fn: Box<
        dyn FnMut(
                std::sync::Arc<std::sync::Mutex<B>>,
            ) -> Pin<Box<dyn Future<Output = NodeResult> + Send>>
            + Send
            + Sync,
    >,
    node_name: &'static str,
    _phantom: std::marker::PhantomData<B>,
}

impl<B: Blackboard> ActionNode<B> {
    pub fn new<F, Fut>(mut action_fn: F) -> Self
    where
        F: FnMut(std::sync::Arc<std::sync::Mutex<B>>) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = NodeResult> + Send + 'static,
    {
        let boxed_fn = Box::new(move |bb: std::sync::Arc<std::sync::Mutex<B>>| {
            Box::pin(action_fn(bb)) as Pin<Box<dyn Future<Output = NodeResult> + Send>>
        });
        Self {
            action_fn: boxed_fn,
            node_name: "Action",
            _phantom: std::marker::PhantomData,
        }
    }

    pub fn with_name<F, Fut>(mut action_fn: F, name: &'static str) -> Self
    where
        F: FnMut(std::sync::Arc<std::sync::Mutex<B>>) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = NodeResult> + Send + 'static,
    {
        let boxed_fn = Box::new(move |bb: std::sync::Arc<std::sync::Mutex<B>>| {
            Box::pin(action_fn(bb)) as Pin<Box<dyn Future<Output = NodeResult> + Send>>
        });
        Self {
            action_fn: boxed_fn,
            node_name: name,
            _phantom: std::marker::PhantomData,
        }
    }
}

#[async_trait]
impl<B: Blackboard> Node<B> for ActionNode<B> {
    async fn tick(&mut self, blackboard: std::sync::Arc<std::sync::Mutex<B>>) -> NodeResult {
        (self.action_fn)(blackboard).await
    }

    fn name(&self) -> &str {
        self.node_name
    }
}

// ============================================================================
// DECORATOR NODES
// ============================================================================

/// Inverter node - flips success/failure
pub struct InverterNode<B: Blackboard> {
    child: Box<NodeEnum<B>>,
}

impl<B: Blackboard> InverterNode<B> {
    pub fn new(child: Box<NodeEnum<B>>) -> Self {
        Self { child }
    }
}

#[async_trait]
impl<B: Blackboard> Node<B> for InverterNode<B> {
    async fn tick(&mut self, blackboard: std::sync::Arc<std::sync::Mutex<B>>) -> NodeResult {
        Box::pin(async move {
            match self.child.tick(blackboard.clone()).await? {
                NodeStatus::Success => Ok(NodeStatus::Failure),
                NodeStatus::Failure => Ok(NodeStatus::Success),
                NodeStatus::Running => Ok(NodeStatus::Running),
            }
        })
        .await
    }

    fn name(&self) -> &str {
        "Inverter"
    }
}

/// Retry node - retries child on failure
pub struct RetryNode<B: Blackboard> {
    child: Box<NodeEnum<B>>,
    max_attempts: usize,
    current_attempts: usize,
}

impl<B: Blackboard> RetryNode<B> {
    pub fn new(max_attempts: usize, child: Box<NodeEnum<B>>) -> Self {
        Self {
            child,
            max_attempts,
            current_attempts: 0,
        }
    }
}

#[async_trait]
impl<B: Blackboard> Node<B> for RetryNode<B> {
    async fn tick(&mut self, blackboard: std::sync::Arc<std::sync::Mutex<B>>) -> NodeResult {
        Box::pin(async move {
            loop {
                match self.child.tick(blackboard.clone()).await? {
                    NodeStatus::Success => {
                        self.current_attempts = 0;
                        return Ok(NodeStatus::Success);
                    }
                    NodeStatus::Running => {
                        return Ok(NodeStatus::Running);
                    }
                    NodeStatus::Failure => {
                        self.current_attempts += 1;
                        if self.current_attempts >= self.max_attempts {
                            self.current_attempts = 0;
                            return Ok(NodeStatus::Failure);
                        }
                    }
                }
            }
        })
        .await
    }

    fn name(&self) -> &str {
        "Retry"
    }
}

/// Timeout node - fails if child doesn't complete within duration
pub struct TimeoutNode<B: Blackboard> {
    child: Box<NodeEnum<B>>,
    duration: Duration,
    start_time: Option<Instant>,
}

impl<B: Blackboard> TimeoutNode<B> {
    pub fn new(duration: Duration, child: Box<NodeEnum<B>>) -> Self {
        Self {
            child,
            duration,
            start_time: None,
        }
    }

    pub fn from_secs(secs: f64, child: Box<NodeEnum<B>>) -> Self {
        Self::new(Duration::from_secs_f64(secs), child)
    }

    pub fn from_millis(millis: u64, child: Box<NodeEnum<B>>) -> Self {
        Self::new(Duration::from_millis(millis), child)
    }

    pub fn from_micros(micros: u64, child: Box<NodeEnum<B>>) -> Self {
        Self::new(Duration::from_micros(micros), child)
    }

    pub fn from_nanos(nanos: u64, child: Box<NodeEnum<B>>) -> Self {
        Self::new(Duration::from_nanos(nanos), child)
    }
}

#[async_trait]
impl<B: Blackboard> Node<B> for TimeoutNode<B> {
    async fn tick(&mut self, blackboard: std::sync::Arc<std::sync::Mutex<B>>) -> NodeResult {
        Box::pin(async move {
            if self.start_time.is_none() {
                self.start_time = Some(Instant::now());
            }
            if let Some(start) = self.start_time {
                if start.elapsed() >= self.duration {
                    self.start_time = None;
                    return Ok(NodeStatus::Failure);
                }
            }
            match self.child.tick(blackboard.clone()).await? {
                NodeStatus::Success | NodeStatus::Failure => {
                    self.start_time = None;
                    Ok(NodeStatus::Success)
                }
                NodeStatus::Running => Ok(NodeStatus::Running),
            }
        })
        .await
    }

    fn name(&self) -> &str {
        "Timeout"
    }
}

/// Subtree node - embeds another behavior tree
pub struct SubtreeNode<B: Blackboard> {
    subtree: Box<BehaviorTree<B>>,
    label: &'static str,
}

impl<B: Blackboard> SubtreeNode<B> {
    pub fn new(subtree: Box<BehaviorTree<B>>, label: &'static str) -> Self {
        Self { subtree, label }
    }
}

#[async_trait]
impl<B: Blackboard> Node<B> for SubtreeNode<B> {
    async fn tick(&mut self, blackboard: std::sync::Arc<std::sync::Mutex<B>>) -> NodeResult {
        Box::pin(async move { self.subtree.tick(blackboard).await }).await
    }

    fn name(&self) -> &str {
        "Subtree"
    }
}

// ============================================================================
// MACROS
// ============================================================================

#[macro_export]
macro_rules! action {
    ($action_fn:ident) => {
        NodeEnum::Action($crate::meristem::ActionNode::with_name($action_fn, stringify!($action_fn)))
    };
    ($action_fn:expr) => {
        NodeEnum::Action($crate::meristem::ActionNode::new($action_fn))
    };
    ($action_fn:expr, $name:literal) => {
        NodeEnum::Action($crate::meristem::ActionNode::with_name($action_fn, $name))
    };
}

#[macro_export]
macro_rules! selector {
    ($($child:expr),+ $(,)?) => {
        NodeEnum::Selector($crate::meristem::SelectorNode::new(vec![$(Box::new($child)),+]))
    };
}

#[macro_export]
macro_rules! sequence {
    ($($child:expr),+ $(,)?) => {
        NodeEnum::Sequence($crate::meristem::SequenceNode::new(vec![$(Box::new($child)),+]))
    };
}

#[macro_export]
macro_rules! inverter {
    ($child:expr) => {
        NodeEnum::Inverter($crate::meristem::InverterNode::new(Box::new($child)))
    };
}

#[macro_export]
macro_rules! retry {
    ($max_attempts:expr, $child:expr) => {
        NodeEnum::Retry($crate::meristem::RetryNode::new(
            $max_attempts,
            Box::new($child),
        ))
    };
}

#[macro_export]
macro_rules! timeout {
    ($duration:expr, $child:expr) => {
        NodeEnum::Timeout($crate::meristem::TimeoutNode::new(
            $duration,
            Box::new($child),
        ))
    };
    (secs: $secs:expr, $child:expr) => {
        NodeEnum::Timeout($crate::meristem::TimeoutNode::from_secs(
            $secs,
            Box::new($child),
        ))
    };
    (millis: $millis:expr, $child:expr) => {
        NodeEnum::Timeout($crate::meristem::TimeoutNode::from_millis(
            $millis,
            Box::new($child),
        ))
    };
    (micros: $micros:expr, $child:expr) => {
        NodeEnum::Timeout($crate::meristem::TimeoutNode::from_micros(
            $micros,
            Box::new($child),
        ))
    };
    (nanos: $nanos:expr, $child:expr) => {
        NodeEnum::Timeout($crate::meristem::TimeoutNode::from_nanos(
            $nanos,
            Box::new($child),
        ))
    };
}

#[macro_export]
macro_rules! behavior_tree {
    ($root:expr) => {{
        let name = stringify!($root);
        $crate::meristem::BehaviorTree::with_name($root, name)
    }};
}

#[macro_export]
macro_rules! subtree {
    ($tree:ident) => {
        NodeEnum::Subtree($crate::meristem::SubtreeNode::new(Box::new($tree), stringify!($tree)))
    };
}

// ============================================================================
// TESTS
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug)]
    struct TestBlackboard {
    counter: i32,
    }

    impl Blackboard for TestBlackboard {}

    // Inline closures for action! macro calls

    #[tokio::test]
    async fn test_basic_selector() {
        let mut tree = behavior_tree! {
            selector! {
                action!(|_bb: std::sync::Arc<std::sync::Mutex<TestBlackboard>>| async move {
                    Ok(NodeStatus::Failure)
                }),
                action!(|bb: std::sync::Arc<std::sync::Mutex<TestBlackboard>>| async move {
                    let mut lock = bb.lock().unwrap();
                    lock.counter += 1;
                    Ok(NodeStatus::Success)
                })
            }
        };

        let blackboard = std::sync::Arc::new(std::sync::Mutex::new(TestBlackboard {
            counter: 0,
        }));
        let result = tree.tick(blackboard.clone()).await.unwrap();

        assert_eq!(result, NodeStatus::Success);
        assert_eq!(blackboard.lock().unwrap().counter, 1);
    }

    #[tokio::test]
    async fn test_basic_sequence() {
        let mut tree = behavior_tree! {
            sequence! {
                action!(|bb: std::sync::Arc<std::sync::Mutex<TestBlackboard>>| async move {
                    let mut lock = bb.lock().unwrap();
                    lock.counter += 1;
                    Ok(NodeStatus::Success)
                }),
                action!(|bb: std::sync::Arc<std::sync::Mutex<TestBlackboard>>| async move {
                    let lock = bb.lock().unwrap();
                    if lock.counter > 0 {
                        Ok(NodeStatus::Success)
                    } else {
                        Ok(NodeStatus::Failure)
                    }
                })
            }
        };

        let blackboard = std::sync::Arc::new(std::sync::Mutex::new(TestBlackboard {
            counter: 0,
        }));
        let result = tree.tick(blackboard.clone()).await.unwrap();

        assert_eq!(result, NodeStatus::Success);
        assert_eq!(blackboard.lock().unwrap().counter, 1);
    }

    #[tokio::test]
    async fn test_retry_node() {
        let attempts = std::sync::Arc::new(std::sync::Mutex::new(0));
        let attempts_clone = attempts.clone();
        let mut tree = behavior_tree! {
            retry! {
                3,
                action!(move |_bb: std::sync::Arc<std::sync::Mutex<TestBlackboard>>| {
                    let attempts = attempts_clone.clone();
                    Box::pin(async move {
                        let mut lock = attempts.lock().unwrap();
                        *lock += 1;
                        if *lock < 3 {
                            Ok(NodeStatus::Failure)
                        } else {
                            Ok(NodeStatus::Success)
                        }
                    })
                })
            }
        };

        let blackboard = std::sync::Arc::new(std::sync::Mutex::new(TestBlackboard {
            counter: 0,
        }));
        let result = tree.tick(blackboard.clone()).await.unwrap();

        assert_eq!(result, NodeStatus::Success);
        assert_eq!(*attempts.lock().unwrap(), 3);
    }
}
