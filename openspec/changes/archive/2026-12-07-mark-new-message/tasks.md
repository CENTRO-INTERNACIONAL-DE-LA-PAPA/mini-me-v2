# Tasks

## 1. Mark the text to answer

- [x] 1.1 In `sidecar/src/mini_me_sidecar/adapters/model_chat.py`, put the label before the text
  in the material `opening_messages` builds: "The user's new message, to answer now:", or
  "<Name>'s request, handed to you, to answer now:" when the run's message is a Mini-Me's reply
  (its author's name from the call's Mini-Me list). Verify: `cd sidecar && uv run pytest` passes,
  and with Developer mode's input records on, a reply's last turn shows the label.

## 2. Check in the app

- [x] 2.1 Reproduce #276: after a Coder reply that saved `mean_yield_per_variety.png` and other
  Mini-Mes' replies, send "Add #mean_yield_per_variety.png to #Mean Yield by Variety in Field
  Trial.qmd": Assistant reads the document and suggests adding the image. Then have a Mini-Me
  hand off to Coder, and check Coder's input record shows "<Name>'s request, handed to you, to
  answer now:".
