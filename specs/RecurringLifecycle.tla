------------------------- MODULE RecurringLifecycle -------------------------
(*
  Models OrbitMoney's recurring subscription & bill lifecycle (src/detector.rs, src/api.rs).
  Verifies safety invariants matching proofs/OrbitMoneyProofs/FinancialKernel.lean
  under atomic BEGIN IMMEDIATE / COMMIT rescan, idempotent CSV/OFX import, and user updates.
*)
EXTENDS Integers, FiniteSets

CONSTANTS StreamIds, IncomeStreams, Costs, MaxCost

VARIABLES txCount, txLinked, streams, status, annualCost, savedAnnual, hikeFlag

vars == <<txCount, txLinked, streams, status, annualCost, savedAnnual, hikeFlag>>

Statuses == {"active", "canceled", "negotiated", "ignored"}
ReqSavedValues == {-5, 0, 5, 10, 25}

Clamp(lo, hi, x) ==
    IF x < lo THEN lo ELSE IF x > hi THEN hi ELSE x

ComputeSavedAnnual(cost, st, hasReq, reqVal) ==
    LET cap == IF cost >= 0 THEN cost ELSE 0 IN
    CASE st = "active"     -> 0
      [] st = "ignored"    -> 0
      [] st = "canceled"   -> IF hasReq THEN Clamp(0, cap, reqVal) ELSE cap
      [] st = "negotiated" -> IF hasReq THEN Clamp(0, cap, reqVal) ELSE 0
      [] OTHER             -> 0

EffectiveAnnualCost(cost, st, saved) ==
    CASE st = "active"     -> IF cost >= 0 THEN cost ELSE 0
      [] st = "negotiated" -> IF cost - saved >= 0 THEN cost - saved ELSE 0
      [] OTHER             -> 0

Init ==
    /\ txCount = [s \in StreamIds |-> 0]
    /\ txLinked = [s \in StreamIds |-> FALSE]
    /\ streams = {}
    /\ status = [s \in StreamIds |-> "active"]
    /\ annualCost = [s \in StreamIds |-> 0]
    /\ savedAnnual = [s \in StreamIds |-> 0]
    /\ hikeFlag = [s \in StreamIds |-> FALSE]

(* Idempotent import: increments count up to 2 (sufficient to detect recurrence). *)
ImportTx(s) ==
    /\ s \in StreamIds
    /\ txCount' = [txCount EXCEPT ![s] = IF @ < 2 THEN @ + 1 ELSE @]
    /\ UNCHANGED <<txLinked, streams, status, annualCost, savedAnnual, hikeFlag>>

(* Atomic BEGIN IMMEDIATE .. COMMIT rescan matching run_recurring_detection in src/detector.rs. *)
RunDetection ==
    \E costMap \in [StreamIds -> Costs], hikeMap \in [StreamIds -> BOOLEAN] :
        /\ \A s \in IncomeStreams : hikeMap[s] = FALSE
        /\ LET newStreams == {s \in StreamIds : txCount[s] >= 2}
               newStatus == [s \in StreamIds |->
                   IF s \in newStreams /\ s \in streams THEN status[s] ELSE "active"]
               newCost == [s \in StreamIds |->
                   IF s \in newStreams THEN costMap[s] ELSE 0]
               newSaved == [s \in StreamIds |->
                   IF s \in newStreams /\ s \in streams
                   THEN ComputeSavedAnnual(costMap[s], status[s], TRUE, savedAnnual[s])
                   ELSE 0]
               newHike == [s \in StreamIds |->
                   IF s \in newStreams THEN hikeMap[s] ELSE FALSE]
           IN /\ streams' = newStreams
              /\ status' = newStatus
              /\ annualCost' = newCost
              /\ savedAnnual' = newSaved
              /\ hikeFlag' = newHike
              /\ txLinked' = [s \in StreamIds |-> s \in newStreams]
              /\ UNCHANGED txCount

(* User changes recurring status with optional explicit savings (matches handle_update_recurring). *)
UpdateStatus(s, newSt, hasReq, reqVal) ==
    /\ s \in streams
    /\ newSt \in Statuses
    /\ status' = [status EXCEPT ![s] = newSt]
    /\ savedAnnual' = [savedAnnual EXCEPT ![s] =
           ComputeSavedAnnual(annualCost[s], newSt, hasReq, reqVal)]
    /\ UNCHANGED <<txCount, txLinked, streams, annualCost, hikeFlag>>

(* User updates saved_annual_cents directly without changing status. *)
UpdateSavings(s, reqVal) ==
    /\ s \in streams
    /\ savedAnnual' = [savedAnnual EXCEPT ![s] =
           ComputeSavedAnnual(annualCost[s], status[s], TRUE, reqVal)]
    /\ UNCHANGED <<txCount, txLinked, streams, status, annualCost, hikeFlag>>

(* Clears all user data atomically (matches clear_all_user_data). *)
ClearData ==
    /\ Init

Next ==
    \/ \E s \in StreamIds : ImportTx(s)
    \/ RunDetection
    \/ \E s \in streams, st \in Statuses :
           \/ UpdateStatus(s, st, FALSE, 0)
           \/ \E r \in ReqSavedValues : UpdateStatus(s, st, TRUE, r)
    \/ \E s \in streams, r \in ReqSavedValues : UpdateSavings(s, r)
    \/ ClearData

Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ txCount \in [StreamIds -> 0..2]
    /\ txLinked \in [StreamIds -> BOOLEAN]
    /\ streams \subseteq StreamIds
    /\ status \in [StreamIds -> Statuses]
    /\ annualCost \in [StreamIds -> ({0} \cup Costs)]
    /\ savedAnnual \in [StreamIds -> 0..MaxCost]
    /\ hikeFlag \in [StreamIds -> BOOLEAN]

SavingsBounds ==
    \A s \in StreamIds :
        /\ 0 <= savedAnnual[s]
        /\ savedAnnual[s] <= annualCost[s]
        /\ (s \notin streams \/ status[s] \in {"active", "ignored"}) => savedAnnual[s] = 0

EffectiveCostNonNeg ==
    \A s \in streams :
        LET eff == EffectiveAnnualCost(annualCost[s], status[s], savedAnnual[s])
        IN 0 <= eff /\ eff <= annualCost[s]

CostConservation ==
    \A s \in streams :
        status[s] = "negotiated" =>
            EffectiveAnnualCost(annualCost[s], status[s], savedAnnual[s]) + savedAnnual[s] = annualCost[s]

IncomeNeverHikes ==
    \A s \in IncomeStreams : hikeFlag[s] = FALSE

NoOrphanRecurringLinks ==
    \A s \in StreamIds : txLinked[s] => s \in streams
=============================================================================
