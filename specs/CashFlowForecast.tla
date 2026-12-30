-------------------------- MODULE CashFlowForecast --------------------------
(*
  Models OrbitMoney's daily checking cash-flow forecast (handle_calendar in src/api.rs).
  Verifies running balance accounting, lowest-balance tracking, and low-balance alert accuracy.
*)
EXTENDS Integers

CONSTANTS StartCash, HorizonDays, LowThreshold, BillAmount, IncomeAmount

VARIABLES day, cash, totalBills, totalIncome, minCash, minDay, lowAlert

vars == <<day, cash, totalBills, totalIncome, minCash, minDay, lowAlert>>

Init ==
    /\ day = 0
    /\ cash = StartCash
    /\ totalBills = 0
    /\ totalIncome = 0
    /\ minCash = StartCash
    /\ minDay = 0
    /\ lowAlert = (StartCash < LowThreshold)

Advance(newDay, newCash, newBills, newIncome) ==
    LET nextMin == IF newCash < minCash THEN newCash ELSE minCash
        nextMinDay == IF newCash < minCash THEN newDay ELSE minDay
    IN /\ day' = newDay
       /\ cash' = newCash
       /\ totalBills' = newBills
       /\ totalIncome' = newIncome
       /\ minCash' = nextMin
       /\ minDay' = nextMinDay
       /\ lowAlert' = (nextMin < LowThreshold)

StepNoEvent ==
    /\ day < HorizonDays
    /\ Advance(day + 1, cash, totalBills, totalIncome)

StepBill ==
    /\ day < HorizonDays
    /\ Advance(day + 1, cash - BillAmount, totalBills + BillAmount, totalIncome)

StepIncome ==
    /\ day < HorizonDays
    /\ Advance(day + 1, cash + IncomeAmount, totalBills, totalIncome + IncomeAmount)

(* Keeps specification deadlock-free after reaching HorizonDays. *)
ResetHorizon ==
    /\ day = HorizonDays
    /\ Init

Next ==
    \/ StepNoEvent
    \/ StepBill
    \/ StepIncome
    \/ ResetHorizon

Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ day \in 0..HorizonDays
    /\ cash \in Int
    /\ totalBills \in 0..(HorizonDays * BillAmount)
    /\ totalIncome \in 0..(HorizonDays * IncomeAmount)
    /\ minCash \in Int
    /\ minDay \in 0..HorizonDays
    /\ lowAlert \in BOOLEAN

BalanceAccounting ==
    cash = StartCash + totalIncome - totalBills

MinIsLowerBound ==
    /\ minCash <= cash
    /\ minCash <= StartCash

MinDayValid ==
    0 <= minDay /\ minDay <= day

LowAlertAccurate ==
    lowAlert <=> (minCash < LowThreshold)
=============================================================================
