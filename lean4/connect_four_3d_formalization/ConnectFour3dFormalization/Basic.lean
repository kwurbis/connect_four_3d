--goal: Building an interactive tic-tac-toe game with a solver that we can use to play againt the computer

inductive Marker where
| x : Marker
| o : Marker

def Position := Fin 3 × Fin 3
def GameState := Position → Option Marker
def InitialGameState : GameState := fun _ => none

def VerticalLine  (a b c : Position ) : Prop :=
  (a.fst = b.fst) ∧ (b.fst = c.fst)

def DiagonalLine  (a b c : Position ) : Prop :=
     ((a.fst = a.snd ∧ b.fst = b.snd ∧ c.fst = c.snd) ∨
     (a.fst.val + a.snd.val = 2
      ∧ b.fst.val + b.snd.val = 2
      ∧ c.fst.val + c.snd.val = 2))

def HorizontalLine (a b c : Position) : Prop :=
      (a.snd = b.snd) ∧ (b.snd = c.snd)


def allPositions : List Position := id <|
  do
  let coords : List (Fin 3) := [⟨0, by decide⟩, ⟨1, by decide⟩, ⟨2, by decide⟩]
    coords.flatMap fun r => coords.map fun c => (r, c)


-- 2. Filtert die Liste nach den Steinen von Spieler X
def getPositionsOf (state : GameState) (m : Marker) : List Position :=
  allPositions.filter fun p => state p == some m

def isGameOver (state : GameState) :Prop := sorry
-- check if one player has a line of a single color
-- get a set / list for all placed stones of player x and of player y
-- evaluate all three stone positions for either player, check if one mathces the differnt line conditions



def getGameResult (state : GameState) : Option Marker := sorry
-- get the color of the winning line

-- surpress the warnings
instance (state : GameState) : Decidable (isGameOver state) :=
  sorry

-- N.B. the map is only valid when the position chosen is empty (Option), what happens when there are no more moves left
def Strategy := GameState → Position

def make_move : (state: GameState) → (pos : Option Position) → (marker: Marker) → GameState := sorry

-- the partial def here is not good, we know that tic tac toe always ends, if with a draw
partial def Evaluation (x_strategy o_strategy : Strategy) (state:GameState) (is_x_turn : Bool) : Option Marker :=
  if isGameOver state then
    getGameResult state
  else
    let current_strategy := if is_x_turn then x_strategy else o_strategy
    let next_move     := current_strategy state
    let next_marker   := if is_x_turn then Marker.x else Marker.o
    let next_state    := make_move state next_move next_marker

    -- 3. "Nächster Schleifendurchlauf" via Rekursion
    Evaluation x_strategy o_strategy next_state (!is_x_turn)
