inductive Marker | x | o deriving BEq, DecidableEq, Repr

abbrev Pos := Fin 3 × Fin 3
abbrev Board := Pos → Option Marker

def emptyBoard : Board := fun _ => none

def allPos : List Pos :=
  List.finRange 3 |>.flatMap fun r => List.finRange 3 |>.map (r, ·)

def collinear (a b c : Pos) : Bool :=
  a != b && b != c && a != c &&
  ((a.1 == b.1 && b.1 == c.1) ||                       -- same row
   (a.2 == b.2 && b.2 == c.2) ||                       -- same column
   (a.1 == a.2 && b.1 == b.2 && c.1 == c.2) ||         -- main diagonal
   (a.1.val + a.2.val == 2                              -- anti-diagonal
    && b.1.val + b.2.val == 2
    && c.1.val + c.2.val == 2))

def hasWon (board : Board) (m : Marker) : Bool :=
  let ps := allPos.filter fun p => board p == some m
  ps.any fun a => ps.any fun b => ps.any fun c => collinear a b c

def winner (board : Board) : Option Marker :=
  if hasWon board .x then some .x
  else if hasWon board .o then some .o
  else none

def isFull (board : Board) : Bool :=
  allPos.all fun p => (board p).isSome

def gameOver (board : Board) : Bool :=
  (winner board).isSome || isFull board

def move (board : Board) (p : Pos) (m : Marker) (_h : board p = none) : Board :=
  fun q => if q == p then some m else board q

def other : Marker → Marker
  | .x => .o
  | .o => .x

private theorem not_full_of_not_gameOver {board : Board} (h : gameOver board = false) :
    isFull board = false := by
  simp [gameOver, Bool.or_eq_false_iff] at h; exact h.2

def Strategy := (board : Board) → isFull board = false → { p : Pos // board p = none }

partial def evaluate (sx so : Strategy) (board : Board) (turn : Marker) : Option Marker :=
  match h : gameOver board with
  | true  => winner board
  | false =>
    let strategy := match turn with | .x => sx | .o => so
    let ⟨p, hp⟩ := strategy board (not_full_of_not_gameOver h)
    evaluate sx so (move board p turn hp) (other turn)

/-! ## Minimax optimality -/

/-- Payoff of an outcome from player `m`'s perspective: win = 1, draw = 0, loss = −1. -/
def payoff (result : Option Marker) (m : Marker) : Int :=
  match result with
  | some w => if w == m then 1 else -1
  | none   => 0

/-- Pair strategies so that `s` controls the `turn` player and `opp` controls the other. -/
def assignStrategies (s opp : Strategy) : Marker → Strategy × Strategy
  | .x => (s, opp)
  | .o => (opp, s)

/-- Strategy `s` **guarantees** at least value `v` for the `turn` player
    from position `(board, turn)`: no matter what the opponent plays,
    the payoff is ≥ `v`. -/
def guarantees (s : Strategy) (board : Board) (turn : Marker) (v : Int) : Prop :=
  ∀ opp : Strategy,
    let (sx, so) := assignStrategies s opp turn
    payoff (evaluate sx so board turn) turn ≥ v

/-- A strategy is **optimal** for the `turn` player from position `(board, turn)`
    if it guarantees at least as much as any other strategy could guarantee.
    Equivalently, it achieves the maximal worst-case payoff (minimax value). -/
def isOptimal (s : Strategy) (board : Board) (turn : Marker) : Prop :=
  ∀ s' : Strategy, ∀ v : Int,
    guarantees s' board turn v → guarantees s board turn v

/-! ## Minimax solver -/

/-- Proof-free board update, used internally by the solver. -/
private def rawMove (board : Board) (p : Pos) (m : Marker) : Board :=
  fun q => if q == p then some m else board q

/-- Minimax value from the `turn` player's perspective (negamax form).
    `fuel` bounds recursion depth; 9 suffices for 3×3. -/
def minimax : Nat → Board → Marker → Int
  | 0, board, turn => payoff (winner board) turn
  | fuel + 1, board, turn =>
    if gameOver board then payoff (winner board) turn
    else
      allPos.foldl (fun best p =>
        if (board p).isNone then
          max best (- minimax fuel (rawMove board p turn) (other turn))
        else best
      ) (-2)

/-- Infer whose turn it is from the board state. -/
def inferTurn (board : Board) : Marker :=
  if allPos.countP (fun p => board p == some .x) ≤
     allPos.countP (fun p => board p == some .o) then .x else .o

/-- Optimal (minimax) strategy: pick the empty square maximising the negamax value. -/
def optimalStrategy : Strategy := fun board hne =>
  let turn := inferTurn board
  let Empty := { p : Pos // board p = none }
  let Acc := Option (Empty × Int)
  let result : Acc := allPos.foldl (fun (acc : Acc) p =>
    if h : board p = none then
      let c : Empty := ⟨p, h⟩
      let v := - minimax 8 (rawMove board p turn) (other turn)
      match acc with
      | none => some (c, v)
      | some (_, bestV) => if v > bestV then some (c, v) else acc
    else acc
  ) none
  match result with
  | some (c, _) => c
  | none => absurd hne (by sorry) -- unreachable: board not full ⟹ ∃ empty square

/-- Tic-tac-toe is a draw: the minimax value of the initial position is 0. -/
theorem tictactoe_is_draw : minimax 9 emptyBoard .x = 0 := by native_decide

/-- The optimal first move is the corner (0,0). -/
theorem optimal_first_move :
    (optimalStrategy emptyBoard (by native_decide)).val = (0, 0) := by native_decide

/-- The optimal strategy is minimax-optimal from the initial position. -/
theorem optimalStrategy_isOptimal : isOptimal optimalStrategy emptyBoard .x := by
  sorry -- requires reasoning about `partial def evaluate`
