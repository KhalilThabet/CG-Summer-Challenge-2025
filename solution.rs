/////////////////////////////////////////
/// Author : 404TestNotFound       //////
/// /////////////////////////////////////
use std::collections::{HashMap, HashSet};
use rand::prelude::*;
use std::io;

const AGENT_ADVANTAGE_WEIGHT: f32 = 1.0;
const HEALTH_ADVANTAGE_WEIGHT: f32 = 20.5;
const MAP_CONTROL_WEIGHT: f32 = 200.0;

const DEFENSIVE_STANCE_BONUS: f32 = 5.5;
const SPLASH_DAMAGE_REWARD: f32 = 10.2;
const INEFFECTIVE_ATTACK_PENALTY: f32 = -1.2;
const FINISHING_BLOW_REWARD: f32 = 50.5;

const DAMAGE_OUTPUT_WEIGHT: f32 = 2.0;
const MAX_DAMAGE_PER_SHOT: f32 = 30.0;
const AGENT_DIFFERENCE_NORMALIZER: f32 = 4.0;
const WETNESS_DIFFERENCE_NORMALIZER: f32 = 400.0;

const PRESSURING_BONUS: f32 = 5.4;
const OPTIMAL_POSITIONING_REWARD: f32 = 200.3;
const AVOID_BAD_FIGHT_PENALTY: f32 = -5.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct Position {
    x: i32,
    y: i32,
}

impl Position {
    fn manhattan_distance(&self, other: &Position) -> i32 {
        (self.x - other.x).abs() + (self.y - other.y).abs()
    }
}

#[derive(Debug, Clone)]
struct Agent {
    id: i32,
    player_id: i32,
    position: Position,
    is_alive: bool,
    wetness: i32,
    soaking_power: i32,
    optimal_range: i32,
    splash_bombs: i32,
    cooldown: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum CombatAction {
    Shoot(i32),
    Throw(Position),
    HunkerDown,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum MoveAction {
    Move(Position),
    Stay,
}

#[derive(Debug, Clone)]
struct ActionCombo {
    move_action: MoveAction,
    combat_action: CombatAction,
}

#[derive(Clone)]
struct Environment {
    my_id: i32,
    board_width: i32,
    board_height: i32,
    agents: HashMap<i32, Agent>,
    board: Vec<Vec<i32>>,
}

impl Environment {
    fn new(my_id: i32, init_agents: Vec<Agent>, board: Vec<Vec<i32>>, width: i32, height: i32) -> Self {
        Self {
            my_id,
            board_width: width,
            board_height: height,
            agents: init_agents.into_iter().map(|a| (a.id, a)).collect(),
            board,
        }
    }

    fn get_agent(&self, agent_id: i32) -> Option<&Agent> { 
        self.agents.get(&agent_id) 
    }

    fn get_my_agents(&self) -> Vec<&Agent> { 
        self.agents
            .values()
            .filter(|a| a.is_alive && a.player_id == self.my_id)
            .collect() 
    }

    fn get_enemy_agents(&self) -> Vec<&Agent> { 
        self.agents
            .values()
            .filter(|a| a.is_alive && a.player_id != self.my_id)
            .collect()
    }
        
    fn is_valid_move(&self, pos: &Position) -> bool {
        pos.x >= 0 
        && pos.x < self.board_width 
        && pos.y >= 0 
        && pos.y < self.board_height 
        && self.board[pos.y as usize][pos.x as usize] == 0
    }

    fn update_turn_state(&mut self, updates: Vec<(i32, Position, i32, i32, i32)>) {

        for agent in self.agents.values_mut() {
            agent.is_alive = false;
        }

        for (id, pos, cooldown, bombs, wetness) in updates {
            if let Some(agent) = self.agents.get_mut(&id) {
                agent.position = pos;
                agent.cooldown = cooldown;
                agent.splash_bombs = bombs;
                agent.wetness = wetness;
                agent.is_alive = true;
            }
        }
    }


    fn apply_team_actions(&mut self, team_actions: &HashMap<i32, ActionCombo>) {
        for (agent_id, action) in team_actions {
            if let Some(mut agent) = self.get_agent(*agent_id).cloned() {
                if let MoveAction::Move(pos) = action.move_action {
                    agent.position = pos;
                }

                match &action.combat_action {
                    CombatAction::Shoot(target_id) => {
                        let damage = if let Some(target) = self.agents.get(target_id) {
                            AgentBrain::calculate_potential_damage(&agent, target, &self)
                        } else { eprintln!("target {} not found", target_id); 0 };
                        
                        if let Some(target) = self.agents.get_mut(target_id){
                            target.wetness = (target.wetness + damage).min(100);
                        }
                    },
                    CombatAction::Throw(throw_pos) => {
                        if agent.splash_bombs > 0 {
                            agent.splash_bombs -= 1;
                            let splash_positions = (-1..=1).flat_map(|dy| 
                                (-1..=1).map(move |dx| 
                                    Position { x: throw_pos.x + dx, y: throw_pos.y + dy }
                                )
                            );
                            for pos in splash_positions {
                                for target_agent in self.agents.values_mut() {
                                    if target_agent.position == pos {
                                        target_agent.wetness = (target_agent.wetness + 30).min(100);
                                    }
                                }
                            }
                        }
                    },
                    CombatAction::HunkerDown => {}
                }
                self.agents.insert(agent.id, agent);
            }
        }
    }
}

struct AgentBrain;

impl AgentBrain {
    fn get_cover_bonus(shooter_pos: &Position, target_pos: &Position, state: &Environment) -> f32 {
        let mut target_cover = 0;
        for (dx, dy) in &[(0, 1), (0, -1), (1, 0), (-1, 0)] {
            let cover_pos = Position { 
                x: target_pos.x + dx,
                y: target_pos.y + dy 
            };

            if cover_pos.x < 0 
                || cover_pos.x >= state.board_width 
                || cover_pos.y < 0 
                || cover_pos.y >= state.board_height {
                continue;
            }

            let cover_type = state.board[cover_pos.y as usize][cover_pos.x as usize];
            if cover_type > 0 {
                if shooter_pos.manhattan_distance(&cover_pos) > 1 && shooter_pos.manhattan_distance(&cover_pos) < shooter_pos.manhattan_distance(target_pos) {
                    target_cover = target_cover.max(cover_type);
                }
            }
        }

        match target_cover {
            1 => 0.50,
            2 => 0.75,
            _ => 0.0,
        }
    }
    
    pub fn calculate_potential_damage(shooter: &Agent, target: &Agent, state: &Environment) -> i32 {
        let dist = shooter.position.manhattan_distance(&target.position);

        let power_penalty = if dist <= shooter.optimal_range { 1.0 } else if dist <= shooter.optimal_range * 2 { 0.5 } else { 0.0 };
        let base_damage = (shooter.soaking_power as f32 * power_penalty).floor();

        let cover_reduction = Self::get_cover_bonus(&shooter.position, &target.position, state);
        let final_damage = base_damage * (1.0 - cover_reduction);

        final_damage.floor() as i32
    }


    fn generate_action_combos(agent: &Agent, state: &Environment) -> Vec<ActionCombo> {
        let mut combos = Vec::new();
        let enemies = state.get_enemy_agents();
        let mut move_options = vec![MoveAction::Stay];

        for (dx, dy) in &[(0, 1), (0, -1), (1, 0), (-1, 0), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
            let move_pos = Position { x: agent.position.x + dx, y: agent.position.y + dy };
            if state.is_valid_move(&move_pos) {
                move_options.push(MoveAction::Move(move_pos));
            }
        }

        for move_action in &move_options {
            let after_move_pos = match move_action {
                MoveAction::Move(p) => *p,
                MoveAction::Stay => agent.position,
            };

            combos.push(ActionCombo { move_action: move_action.clone(), combat_action: CombatAction::HunkerDown });

            if agent.cooldown == 0 {
                for enemy in &enemies {
                    if after_move_pos.manhattan_distance(&enemy.position) <= agent.optimal_range * 2 {
                        combos.push(ActionCombo { move_action: move_action.clone(), combat_action: CombatAction::Shoot(enemy.id) });
                    }
                }
            }
            
            if agent.splash_bombs > 0 {
                for enemy in &enemies {
                     if after_move_pos.manhattan_distance(&enemy.position) <= 4 {
                        combos.push(ActionCombo { move_action: move_action.clone(), combat_action: CombatAction::Throw(enemy.position) });
                     }
                }
            }
        }
        combos
    }


    fn calculate_team_reward(state: &Environment, team_actions: &HashMap<i32, ActionCombo>) -> f32 {
        let mut temp_state = state.clone();
        temp_state.apply_team_actions(team_actions);
        Self::evaluate_strategic_goals(&temp_state) + Self::evaluate_tactical_actions(&temp_state, team_actions, state)
    }

    fn evaluate_strategic_goals(state: &Environment) -> f32 {
        let my_agents = state.get_my_agents();
        let enemy_agents = state.get_enemy_agents();

        if my_agents.is_empty() { return -1_000_000.0; }
        if enemy_agents.is_empty() { return 1_000_000.0; }

        let agent_advantage = (my_agents.len() as f32 - enemy_agents.len() as f32) / AGENT_DIFFERENCE_NORMALIZER * AGENT_ADVANTAGE_WEIGHT;
        
        let my_wetness: i32 = my_agents.iter().map(|a| a.wetness).sum();
        let enemy_wetness: i32 = enemy_agents.iter().map(|a| a.wetness).sum();
        let wetness_advantage = (enemy_wetness - my_wetness) as f32 / WETNESS_DIFFERENCE_NORMALIZER * HEALTH_ADVANTAGE_WEIGHT;
        
        let all_agents = 
            state.agents.values()
                .filter(|a| a.is_alive)
                .collect::<Vec<&Agent>>();
        let mut my_tiles = 0;
        let mut enemy_tiles = 0;
        for x in 0..state.board_width {
            for y in 0..state.board_height {
                let spot = Position { x, y };
                let mut min_my_dist = i32::MAX;
                let mut min_enemy_dist = i32::MAX;
                for agent in &all_agents {
                    let dist_multiplier = if agent.wetness >= 50 { 2 } else { 1 };
                    let dist = agent.position.manhattan_distance(&spot) * dist_multiplier;
                    if agent.player_id == state.my_id { min_my_dist = min_my_dist.min(dist); }
                    else { min_enemy_dist = min_enemy_dist.min(dist); }
                }
                if min_my_dist < min_enemy_dist { my_tiles += 1; }
                else if min_enemy_dist < min_my_dist { enemy_tiles += 1; }
            }
        }
        let tile_control_advantage = (my_tiles - enemy_tiles) as f32 * MAP_CONTROL_WEIGHT;
        
        agent_advantage + wetness_advantage + tile_control_advantage
    }


    fn evaluate_tactical_actions(state_after_action: &Environment, actions: &HashMap<i32, ActionCombo>, state_before_action: &Environment) -> f32 {
        let mut total_tactical_bonus = 0.0;

        for agent in state_before_action.get_my_agents() {
            if let Some(action) = actions.get(&agent.id) {
                let agent_after_action = state_after_action.get_agent(agent.id).unwrap();
                let enemy_agents = state_after_action.get_enemy_agents();
                let my_agents = state_after_action.get_my_agents();

                let incoming_damage: i32 = enemy_agents.iter()
                    .filter(|e| e.cooldown == 0)
                    .map(|e| Self::calculate_potential_damage(e, agent_after_action, state_after_action))
                    .sum();
                
                let mut action_bonus = 0.0;
                if let Some(agent_after_move) = state_after_action.get_agent(agent_after_action.id) {
                    if let Some(closest_enemy) = enemy_agents.iter().min_by_key(|e| e.position.manhattan_distance(&agent_after_move.position)) {
                        let dist_to_enemy = agent_after_move.position.manhattan_distance(&closest_enemy.position);
                        let is_front_liner = agent_after_action.optimal_range <= my_agents.iter().min_by_key(|a| a.optimal_range).unwrap().optimal_range && agent_after_action.splash_bombs > 0;

                        if is_front_liner {
                            action_bonus += (state_after_action.board_width - dist_to_enemy) as f32 / state_after_action.board_width as f32 * PRESSURING_BONUS;
                        } else {
                            let ideal_distance = agent_after_action.optimal_range as f32;
                            let distance_error = (dist_to_enemy as f32 - ideal_distance).abs();

                            action_bonus += (1.0 / (distance_error + 1.0)) * OPTIMAL_POSITIONING_REWARD;
                        }
                    }
                    if let Some(closest_ally) = my_agents.iter().filter(|e| e.position.manhattan_distance(&agent_after_move.position) <= 4).next() {
                        action_bonus -= 5.0;
                    }
                }
                match &action.combat_action {
                    CombatAction::HunkerDown => {
                        let damage_mitigated = (incoming_damage as f32 * 0.25).floor();
                        action_bonus += (damage_mitigated / 100.0) * DEFENSIVE_STANCE_BONUS;
                    },
                    CombatAction::Shoot(target_id) => {
                        if let Some(target) = state_after_action.get_enemy_agents().into_iter().find(|e| e.id == *target_id) {
                            let damage_dealt = Self::calculate_potential_damage(agent_after_action, target, state_after_action);
                            if damage_dealt <= 5 { action_bonus += INEFFECTIVE_ATTACK_PENALTY; }
                            action_bonus += (damage_dealt as f32 / MAX_DAMAGE_PER_SHOT) * DAMAGE_OUTPUT_WEIGHT;
                            if target.wetness + damage_dealt >= 70 { action_bonus += FINISHING_BLOW_REWARD; }
                        }
                    },
                    CombatAction::Throw(throw_pos) => {
                        let mut enemies_hit = 0;
                        let splash_area_min = Position { x: throw_pos.x - 1, y: throw_pos.y - 1 };
                        let splash_area_max = Position { x: throw_pos.x + 1, y: throw_pos.y + 1 };
                        let mut additional_bombing_reward: f32 = 0.0;
                        for enemy in &enemy_agents {
                            if enemy.position.x >= splash_area_min.x && enemy.position.x <= splash_area_max.x &&
                                enemy.position.y >= splash_area_min.y && enemy.position.y <= splash_area_max.y {
                                enemies_hit += 1;
                                additional_bombing_reward += if enemy.soaking_power > 16 {
                                    0.2
                                } else if enemy.soaking_power == 16 {
                                    0.1
                                } else if enemy.splash_bombs != 0 {
                                    0.1 * enemy.splash_bombs as f32
                                } else {
                                    0.0
                                }
                            }
                        }
                        action_bonus += (enemies_hit as f32 / enemy_agents.len() as f32) * SPLASH_DAMAGE_REWARD + additional_bombing_reward;
                    }
                }
                total_tactical_bonus += action_bonus - (incoming_damage as f32 / MAX_DAMAGE_PER_SHOT) * 0.5;
            }
        }
        total_tactical_bonus
    }

    fn is_valid_solution(solution: &HashMap<i32, ActionCombo>, state: &Environment) -> bool {
        let mut occupied_tiles = HashSet::new();
        for (agent_id, action) in solution.iter() {
            let agent_pos = state.get_agent(*agent_id).unwrap().position;
            let dest_pos = match action.move_action {
                MoveAction::Move(pos) => pos,
                MoveAction::Stay => agent_pos,
            };
            if !occupied_tiles.insert(dest_pos) {
                return false;
            }
        }

        true
    }

    pub fn decide_team_actions(state: &Environment) -> HashMap<i32, ActionCombo> {
        let my_agents = state.get_my_agents();
        if my_agents.is_empty() { return HashMap::new(); }

        let mut temp = 10000.0;
        let cooling_rate = 0.998;
        let iterations = 5000;

        let all_possible_actions: HashMap<i32, Vec<ActionCombo>> = my_agents.iter()
            .map(|agent| (agent.id, Self::generate_action_combos(agent, state)))
            .collect();
        
        let mut current_solution = HashMap::new();
        loop {
            current_solution.clear();
            for agent in &my_agents {
                if let Some(actions) = all_possible_actions.get(&agent.id) {
                    if !actions.is_empty() {
                       current_solution.insert(agent.id, actions.choose(&mut rand::thread_rng()).unwrap().clone());
                    }
                }
            }
            if Self::is_valid_solution(&current_solution, state) { break; }
        }

        let mut best_solution = current_solution.clone();
        let mut current_reward = Self::calculate_team_reward(state, &current_solution);
        let mut best_reward = current_reward;

        for _ in 0..iterations {
            if temp <= 1.0 { break; }
            let mut next_solution = current_solution.clone();
            let agent_to_change = my_agents.choose(&mut rand::thread_rng()).unwrap();
            if let Some(new_actions) = all_possible_actions.get(&agent_to_change.id) {
                if !new_actions.is_empty() {
                    let new_action = new_actions.choose(&mut rand::thread_rng()).unwrap().clone();
                    next_solution.insert(agent_to_change.id, new_action);
                }
            }
            if !Self::is_valid_solution(&next_solution, state) { continue; }

            let next_reward = Self::calculate_team_reward(state, &next_solution);
            let acceptance_prob = if next_reward > current_reward { 1.0 } else { f64::exp((next_reward - current_reward) as f64 / temp) };

            if rand::thread_rng().gen::<f64>() < acceptance_prob {
                current_solution = next_solution;
                current_reward = next_reward;
            }

            if current_reward > best_reward {
                best_solution = current_solution.clone();
                best_reward = current_reward;
            }
            
            temp *= cooling_rate;
        }

        best_solution
    }
}

macro_rules! parse_input {
    ($x:expr, $t:ident) => ($x.trim().parse::<$t>().unwrap())
}

fn main() {
    let mut input_line = String::new();
    io::stdin().read_line(&mut input_line).unwrap();
    let my_id: i32 = parse_input!(input_line, i32);

    input_line.clear(); io::stdin().read_line(&mut input_line).unwrap();
    let agent_data_count: i32 = parse_input!(input_line, i32);
    
    let mut initial_agents = Vec::new();
    for _ in 0..agent_data_count {
        input_line.clear(); io::stdin().read_line(&mut input_line).unwrap();
        let inputs: Vec<&str> = input_line.split_whitespace().collect();
        initial_agents.push(Agent {
            id: parse_input!(inputs[0], i32), player_id: parse_input!(inputs[1], i32),
            cooldown: parse_input!(inputs[2], i32), optimal_range: parse_input!(inputs[3], i32),
            soaking_power: parse_input!(inputs[4], i32), splash_bombs: parse_input!(inputs[5], i32),
            position: Position { x: -1, y: -1 }, is_alive: false, wetness: -1,
        });
    }

    input_line.clear(); io::stdin().read_line(&mut input_line).unwrap();
    let inputs: Vec<&str> = input_line.split_whitespace().collect();
    let width: i32 = parse_input!(inputs[0], i32);
    let height: i32 = parse_input!(inputs[1], i32);
    
    let mut board = vec![vec![0; width as usize]; height as usize];
    for i in 0..height as usize {
        input_line.clear(); io::stdin().read_line(&mut input_line).unwrap();
        let inputs: Vec<&str> = input_line.split_whitespace().collect();
        for j in 0..width as usize {
            board[i][j] = parse_input!(inputs[3*j+2], i32);
        }
    }

    let mut game_state = Environment::new(my_id, initial_agents, board, width, height);


    loop {

        input_line.clear(); io::stdin().read_line(&mut input_line).unwrap();
        let agent_count: i32 = parse_input!(input_line, i32);
        
        let mut turn_updates = Vec::new();
        for _ in 0..agent_count {
            input_line.clear(); io::stdin().read_line(&mut input_line).unwrap();
            let i: Vec<&str> = input_line.split_whitespace().collect();
            turn_updates.push((parse_input!(i[0], i32), Position { x: parse_input!(i[1], i32), y: parse_input!(i[2], i32) }, parse_input!(i[3], i32), parse_input!(i[4], i32), parse_input!(i[5], i32)));
        }
        input_line.clear(); io::stdin().read_line(&mut input_line).unwrap();

        game_state.update_turn_state(turn_updates);
        

        let team_actions = AgentBrain::decide_team_actions(&game_state);


        for agent in game_state.get_my_agents() {
            let mut command_parts = Vec::new();
            if let Some(action) = team_actions.get(&agent.id) {

                if let MoveAction::Move(pos) = action.move_action {
                    command_parts.push(format!("MOVE {} {}", pos.x, pos.y));
                }
                

                match &action.combat_action {
                    CombatAction::Shoot(target_id) => {
                        let target = game_state.get_agent(*target_id).unwrap();
                        let damage = AgentBrain::calculate_potential_damage(agent, target, &game_state);

                        eprintln!("INFO: Agent {} targettng {} with {} damage", agent.id, target_id, damage);
                        command_parts.push(format!("SHOOT {}; MESSAGE BAM BAM", target_id));
                    },
                    CombatAction::Throw(pos) => command_parts.push(format!("THROW {} {}; MESSAGE Bombing", pos.x, pos.y)),
                    CombatAction::HunkerDown => command_parts.push("HUNKER_DOWN".to_string()),
                }
            }

            if command_parts.is_empty() {
                println!("{}", agent.id);
            } else {
                println!("{};{}", agent.id, command_parts.join(";"));
            }
        }
    }
}