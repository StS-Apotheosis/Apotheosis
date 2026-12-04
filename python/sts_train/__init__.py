"""PPO trainer and evaluation. The torch parts (ppo, models, eval with a checkpoint) run on the
Linux training server only; stats, cpus, rewards.weights_array and eval with --policy random are
numpy only and run anywhere."""
