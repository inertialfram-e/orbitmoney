/-!
  Formal proofs for OrbitMoney's civil calendar math (src/date.rs).
  Zero external dependencies, zero sorry/admit, zero custom axioms.
-/

namespace OrbitMoney.DateMath

def isLeapYear (year : Int) : Bool :=
  (year % 4 == 0 && year % 100 != 0) || year % 400 == 0

def daysInMonth (year : Int) (month : Nat) : Nat :=
  match month with
  | 2 => if isLeapYear year then 29 else 28
  | 4 | 6 | 9 | 11 => 30
  | _ => 31

theorem daysInMonth_bounds (year : Int) (month : Nat) :
    28 ≤ daysInMonth year month ∧ daysInMonth year month ≤ 31 := by
  unfold daysInMonth
  split
  · split <;> omega
  · omega
  · omega

structure CivilDate where
  year : Int
  month : Nat
  day : Nat
  deriving DecidableEq, Repr

def CivilDate.valid (d : CivilDate) : Prop :=
  1 ≤ d.month ∧ d.month ≤ 12 ∧ 1 ≤ d.day ∧ d.day ≤ daysInMonth d.year d.month

def addMonths (d : CivilDate) (delta : Int) : CivilDate :=
  let total : Int := d.year * 12 + (Int.ofNat d.month - 1) + delta
  let y : Int := total / 12
  let m : Nat := (total % 12 + 1).toNat
  let maxD : Nat := daysInMonth y m
  let clampedDay : Nat := if d.day ≤ maxD then d.day else maxD
  { year := y, month := m, day := clampedDay }

theorem addMonths_preserves_valid (d : CivilDate) (delta : Int) (hv : d.valid) :
    (addMonths d delta).valid := by
  have ⟨_, _, hDayPos, _⟩ := hv
  dsimp [addMonths, CivilDate.valid]
  set total : Int := d.year * 12 + (Int.ofNat d.month - 1) + delta
  have hmod0 : 0 ≤ total % 12 := Int.emod_nonneg total (by omega)
  have hmod12 : total % 12 < 12 := Int.emod_lt_of_pos total (by omega)
  have hmaxBounds := daysInMonth_bounds (total / 12) (total % 12 + 1).toNat
  refine ⟨?_, ?_, ?_, ?_⟩
  · omega
  · omega
  · split <;> omega
  · split <;> omega

/-! ## Howard Hinnant Civil <-> Epoch Days (matches src/date.rs) -/

def toEpochDays (d : CivilDate) : Int :=
  let y : Int := d.year - (if d.month ≤ 2 then 1 else 0)
  let era : Int := y / 400
  let yoe : Int := y - era * 400
  let m : Int := Int.ofNat d.month
  let doy : Int := (153 * (m + (if m > 2 then -3 else 9)) + 2) / 5 + Int.ofNat d.day - 1
  let doe : Int := yoe * 365 + yoe / 4 - yoe / 100 + doy
  era * 146097 + doe - 719468

def fromEpochDays (z : Int) : CivilDate :=
  let z' : Int := z + 719468
  let era : Int := z' / 146097
  let doe : Int := z' - era * 146097
  let yoe : Int := (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365
  let y : Int := yoe + era * 400
  let doy : Int := doe - (365 * yoe + yoe / 4 - yoe / 100)
  let mp : Int := (5 * doy + 2) / 153
  let day : Int := doy - (153 * mp + 2) / 5 + 1
  let month : Int := if mp < 10 then mp + 3 else mp - 9
  let year : Int := y + (if month ≤ 2 then 1 else 0)
  { year := year, month := month.toNat, day := day.toNat }

def boundaryDates : List CivilDate :=
  [ { year := 1900, month := 2, day := 28 }
  , { year := 1970, month := 1, day := 1 }
  , { year := 1999, month := 12, day := 31 }
  , { year := 2000, month := 2, day := 29 }
  , { year := 2024, month := 2, day := 29 }
  , { year := 2026, month := 12, day := 28 }
  , { year := 2026, month := 12, day := 31 }
  , { year := 2027, month := 1, day := 1 }
  , { year := 2100, month := 2, day := 28 }
  , { year := 2400, month := 2, day := 29 }
  ]

theorem unix_epoch_is_zero : toEpochDays { year := 1970, month := 1, day := 1 } = 0 := by
  decide

theorem hinnant_boundary_roundtrips :
    boundaryDates.all (fun d => fromEpochDays (toEpochDays d) == d) = true := by
  decide

end OrbitMoney.DateMath
