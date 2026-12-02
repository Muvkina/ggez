# A luau layer on top of ggez

## Note on LLM Usage

A lot of this development was done with the assistance of an llm. However I have a lot of personal experience with the ggez codebase and reviewed all of the changes manually (Especially in regards to the ggez and lez sides of things). I predict the swiftui side I'll have a little less knowledge to be able to review it as well but I will still try. I also am writing some of the code myself still, while using the llm as a helper at times.

Little bit of a personal side tangent I forgot to add earlier. I overall am against the curent way we are handling ai and llms. I don't think the development has been safe or moral. However as someone who primarily likes creating art and occassionally small coding projects, having this as a tool to speed up development of the engine parts and to focus on the things I love doing has been nice.

I still feel yuck from using it to be entirely honest due to the ethical problems with it's development, and I don't plan on continous use of it in the long term.

One other thing to be clear about, generative ai will never be used by me for any art assets or actual game code. I have limited it only to engine features as a jumping point. I do understand it may seem hypocritical to be slightly ok with generative ai for engine code but not game code or art. The way I see it is I personally think all "non creative" code (all code is creative but I mean functional code for low level things) in my perfect would would be open source. So to my world view the way agents were trained is still ethically wrong but to me personally I have less of an issue with it then generating art.

A few things to address my choice to use this over existing options was;

1. I'm familiar with ggez so I'll be able to maintain this for my own use a lot better
2. I want something to code with on iPadOS and the existing options just aren't great (codea and love2d are the best 2 I've found, however codea is platform locked and not open source, and love2d 3d is kind of jank to do and also has less options for me to add new features as I'm not familiar with c++ as much)
3. Luau fixes a lot of my gripes with base lua and using that instead would be really nice

At the end of the day I acknowledge these are justifcations to myself but I wanted to include my thoughts on the usage of it.
