mod common;

use common::tree;

#[test]
fn test_training_program() {
    let source = "\
# Training script
use ml
define EPOCHS as 100
let learning_rate: f32 be 0.001
var loss: f32 be 1.0

define function accuracy(correct: i32, total: i32) returns f32:
    when total is equal to 0:
        return 0.0
    return correct / total

repeat for each epoch in 0..EPOCHS:
    set loss to step(model, learning_rate)
    when loss is less than 0.01 and epoch is at least 10:
        show \"converged\"
    otherwise when not (epoch % 10 is equal to 0):
        show epoch
    otherwise:
        show loss
";

    assert_eq!(
        tree(source),
        "(use ml) (define EPOCHS 100) (let learning_rate: f32 0.001) (var loss: f32 1.0) \
(function accuracy (correct: i32 total: i32) -> f32 (block \
(if (when (eq total 0) (block (return 0.0)))) (return (/ correct total)))) \
(for epoch (range 0 EPOCHS) (block \
(set loss (call step model learning_rate)) \
(if (when (and (lt loss 0.01) (ge epoch 10)) (block (show \"converged\"))) \
(when (not (group (eq (% epoch 10) 0))) (block (show epoch))) \
(otherwise (block (show loss))))))"
    );
}