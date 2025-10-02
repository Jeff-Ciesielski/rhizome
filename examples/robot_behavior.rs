use std::time::Duration;

use rhizome::{behavior_tree, selector, sequence, action, subtree, timeout};

// Import our behavior tree library
use rhizome::meristem::*;

// Define a robot blackboard with multiple capabilities
#[derive(Debug)]
struct RobotBlackboard {
    // Health system
    health: f32,
    max_health: f32,
    
    // Navigation system
    position: (f32, f32),
    destination: Option<(f32, f32)>,
    
    // Combat system
    enemy_detected: bool,
    enemy_position: Option<(f32, f32)>,
    ammo_count: u32,
    
    // Mission system
    mission_complete: bool,
    waypoints: Vec<(f32, f32)>,
    current_waypoint: usize,
}

impl Blackboard for RobotBlackboard {}

// Define capability traits for type safety
trait HealthData {
    fn get_health(&self) -> f32;
    fn set_health(&mut self, health: f32);
    fn is_healthy(&self) -> bool;
}

trait NavigationData {
    fn get_position(&self) -> (f32, f32);
    fn set_position(&mut self, pos: (f32, f32));
    fn get_destination(&self) -> Option<(f32, f32)>;
    fn set_destination(&mut self, dest: (f32, f32));
}

trait CombatData {
    fn enemy_detected(&self) -> bool;
    fn set_enemy_detected(&mut self, detected: bool);
    fn get_ammo(&self) -> u32;
    fn use_ammo(&mut self, amount: u32);
}

trait MissionData {
    fn is_mission_complete(&self) -> bool;
    fn set_mission_complete(&mut self, complete: bool);
    fn get_next_waypoint(&self) -> Option<(f32, f32)>;
    fn advance_waypoint(&mut self);
}

// Implement capability traits
impl HealthData for RobotBlackboard {
    fn get_health(&self) -> f32 { self.health }
    fn set_health(&mut self, health: f32) { 
        self.health = health.min(self.max_health).max(0.0);
    }
    fn is_healthy(&self) -> bool { self.health > self.max_health * 0.3 }
}

impl NavigationData for RobotBlackboard {
    fn get_position(&self) -> (f32, f32) { self.position }
    fn set_position(&mut self, pos: (f32, f32)) { self.position = pos; }
    fn get_destination(&self) -> Option<(f32, f32)> { self.destination }
    fn set_destination(&mut self, dest: (f32, f32)) { self.destination = Some(dest); }
}

impl CombatData for RobotBlackboard {
    fn enemy_detected(&self) -> bool { self.enemy_detected }
    fn set_enemy_detected(&mut self, detected: bool) { self.enemy_detected = detected; }
    fn get_ammo(&self) -> u32 { self.ammo_count }
    fn use_ammo(&mut self, amount: u32) { 
        self.ammo_count = self.ammo_count.saturating_sub(amount);
    }
}

impl MissionData for RobotBlackboard {
    fn is_mission_complete(&self) -> bool { self.mission_complete }
    fn set_mission_complete(&mut self, complete: bool) { self.mission_complete = complete; }
    fn get_next_waypoint(&self) -> Option<(f32, f32)> {
        self.waypoints.get(self.current_waypoint).copied()
    }
    fn advance_waypoint(&mut self) {
        if self.current_waypoint < self.waypoints.len() - 1 {
            self.current_waypoint += 1;
        } else {
            self.set_mission_complete(true);
        }
    }
}

// Action functions for health management
async fn check_health(bb: std::sync::Arc<std::sync::Mutex<RobotBlackboard>>) -> NodeResult {
    let blackboard = bb.lock().unwrap();
    if blackboard.is_healthy() {
        println!("Health check: OK ({})", blackboard.get_health());
        Ok(NodeStatus::Success)
    } else {
        println!("Health check: LOW ({})", blackboard.get_health());
        Ok(NodeStatus::Failure)
    }
}

async fn find_health_pack(bb: std::sync::Arc<std::sync::Mutex<RobotBlackboard>>) -> NodeResult {
    let mut blackboard = bb.lock().unwrap();
    println!("Searching for health pack...");
    let current = blackboard.get_health();
    blackboard.set_health(current + 25.0);
    println!("Health restored to: {}", blackboard.get_health());
    Ok(NodeStatus::Success)
}

// Action functions for navigation
async fn move_to_waypoint(bb: std::sync::Arc<std::sync::Mutex<RobotBlackboard>>) -> NodeResult {
    let mut blackboard = bb.lock().unwrap();
    if let Some(waypoint) = blackboard.get_next_waypoint() {
        println!("Moving to waypoint: {:?}", waypoint);
        blackboard.set_position(waypoint);
        blackboard.advance_waypoint();
        Ok(NodeStatus::Success)
    } else {
        println!("No more waypoints");
        Ok(NodeStatus::Failure)
    }
}

async fn patrol_area(bb: std::sync::Arc<std::sync::Mutex<RobotBlackboard>>) -> NodeResult {
    let blackboard = bb.lock().unwrap();
    let pos = blackboard.get_position();
    println!("Patrolling at position: {:?}", pos);
    Ok(NodeStatus::Running)
}

// Action functions for combat
async fn scan_for_enemies(bb: std::sync::Arc<std::sync::Mutex<RobotBlackboard>>) -> NodeResult {
    let mut blackboard = bb.lock().unwrap();
    println!("Scanning for enemies...");
    let detected = blackboard.get_position().0 as usize % 3 == 0;
    blackboard.set_enemy_detected(detected);
    if detected {
        println!("Enemy detected!");
        Ok(NodeStatus::Success)
    } else {
        println!("No enemies found");
        Ok(NodeStatus::Failure)
    }
}

async fn engage_enemy(bb: std::sync::Arc<std::sync::Mutex<RobotBlackboard>>) -> NodeResult {
    let mut blackboard = bb.lock().unwrap();
    if blackboard.get_ammo() > 0 {
        println!("Engaging enemy! Ammo: {}", blackboard.get_ammo());
        blackboard.use_ammo(1);
        Ok(NodeStatus::Success)
    } else {
        println!("Out of ammo!");
        Ok(NodeStatus::Failure)
    }
}

async fn retreat_to_safety(bb: std::sync::Arc<std::sync::Mutex<RobotBlackboard>>) -> NodeResult {
    let mut blackboard = bb.lock().unwrap();
    println!("Retreating to safety position");
    blackboard.set_position((0.0, 0.0));
    blackboard.set_enemy_detected(false);
    Ok(NodeStatus::Success)
}

// Mission control
async fn check_mission_complete(bb: std::sync::Arc<std::sync::Mutex<RobotBlackboard>>) -> NodeResult {
    let blackboard = bb.lock().unwrap();
    if blackboard.is_mission_complete() {
        println!("Mission completed!");
        Ok(NodeStatus::Success)
    } else {
        println!("Mission still in progress");
        Ok(NodeStatus::Failure)
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("=== Robot Behavior Tree Demo ===\n");
    
    // Create specialized behavior subtrees with trait bounds
    
    // Health management subtree - only requires HealthData
    let health_tree = behavior_tree! {
        selector! {
            action!(check_health),
            sequence! {
                action!(find_health_pack),
                action!(check_health)
            }
        }
    };
    
    // Combat subtree - requires CombatData and NavigationData for retreat
    let combat_tree = behavior_tree! {
        sequence! {
            action!(scan_for_enemies),
            selector! {
                sequence! {
                    action!(engage_enemy),
                    action!(engage_enemy), // Multiple shots
                },
                action!(retreat_to_safety) // If can't engage, retreat
            }
        }
    };
    
    // Navigation subtree - requires NavigationData and MissionData
    let navigation_tree = behavior_tree! {
        selector! {
            action!(move_to_waypoint),
            timeout!(Duration::from_millis(500), action!(patrol_area))
        }
    };
    
    // Main behavior tree combining all subtrees
    // The main blackboard must implement ALL required traits
    let mut main_tree = behavior_tree! {
        selector! {
            action!(check_mission_complete),
            sequence! {
                subtree!(health_tree),
                selector! {
                    subtree!(combat_tree),
                    subtree!(navigation_tree)
                }
            }
        }
    };
    
    // Generate and display the Mermaid diagram
    println!("Behavior Tree Structure:");
    println!("```mermaid\n{}\n```", main_tree.to_mermaid());

    // Create robot blackboard with all capabilities
    let robot = std::sync::Arc::new(std::sync::Mutex::new(RobotBlackboard {
        health: 80.0,
        max_health: 100.0,
        position: (0.0, 0.0),
        destination: None,
        enemy_detected: false,
        enemy_position: None,
        ammo_count: 5,
        mission_complete: false,
        waypoints: vec![(10.0, 10.0), (20.0, 5.0), (15.0, 20.0)],
        current_waypoint: 0,
    }));
    
    // Simulate behavior tree execution
    println!("=== Execution Simulation ===");
    for tick in 1..=8 {
        println!("\n--- Tick {} ---", tick);
        let status = main_tree.tick(robot.clone()).await;
        match status {
            Ok(NodeStatus::Success) => {
                println!("Tree returned: Success");
                if robot.lock().unwrap().is_mission_complete() {
                    break;
                }
            }
            Ok(NodeStatus::Failure) => println!("Tree returned: Failure"),
            Ok(NodeStatus::Running) => println!("Tree returned: Running"),
            Err(e) => println!("Tree error: {}", e),
        }
        // Show current robot state
        let robot_guard = robot.lock().unwrap();
        println!("Robot state - Health: {}, Pos: {:?}, Ammo: {}, Mission: {}", 
                robot_guard.health, robot_guard.position, robot_guard.ammo_count, 
                if robot_guard.mission_complete { "Complete" } else { "Active" });
        drop(robot_guard);
        // Simulate some damage over time for demo
        if tick % 3 == 0 {
            let mut robot_guard = robot.lock().unwrap();
            let health = robot_guard.get_health();
            robot_guard.set_health(health - 10.0);
        }
    }
    
    println!("\n=== Demo Complete ===");
    Ok(())
}