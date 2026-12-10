# Made from the code by `just words` (tools/words/extract.py): never edit by hand.

# A setting's title on the Index page, under the index of meaning: whether searches by meaning (about:) also find files by what their text says, not only by their names.
semantic_contents = Also index what texts say

# A choice of how much of each document's text the index of meaning reads: all that Skwir keeps of a text. size: that most, as a size (2 MiB).
semantic_contents_all = All of it, up to { $size }

# What the Index page says of the switch of the index of what texts say.
semantic_contents_description_first = Searches by meaning also find documents by what their text says.

# What a setting's description says after its first sentence, in its tooltip.
semantic_contents_description_more = Turning it on reads every document again. What each says is kept in the cache, within the room the index of meaning may take.

# A choice of how much of each document's text the index of meaning reads: its beginning. size: how much, as a size (64 KiB).
semantic_contents_first = The first { $size }

# A setting's title on the Index page, under the index of meaning: how much of each document's text is read to find it by what it says.
semantic_contents_kib = Text read of each document

# What the Index page says of the length of text the index of meaning reads.
semantic_contents_kib_description_first = How much of each document's text searches by meaning read.

# What a setting's description says after its first sentence, in its tooltip.
semantic_contents_kib_description_more = More finds what a long document says further in, and takes more room. A change reads every document again.

# Said while the model of searches by meaning is fetched: Skwir's copy failed, so the authors' original is downloaded instead and made smaller here. error: what failed; server: the website read now, as written (huggingface.co).
semantic_fell_back = Skwir's copy of the model could not be had ({ $error }): its original is read from { $server }

# An action's name in F1's list and for agents: download the model that searches by meaning (about:) need.
semantic_fetch = Fetch the Model of Searches by Meaning

# A button on the model's line in Settings › Index: download the model of searches by meaning.
semantic_fetch_button = Fetch

# Read by agents and in F1's list of actions. semantic.source, skwir, original, about: and index.build are written as is; offered and original: websites, as written (github.com, huggingface.co).
semantic_fetch_description = Download the model searches by meaning (about:) need into Skwir's data folder, from the server `semantic.source` names: Skwir's copy at { $offered } (`skwir`, the default; its original at { $original } where it cannot be had), or the original alone, made smaller here (`original`). Each file is checked against its pinned size and hash; nothing else is sent or fetched. Shown in Activity, with Cancel, until the model is in place; searches by meaning answer from the next time the folders indexed are read (`index.build` reads them now).

# A button of the question asking whether to download the model of searches by meaning.
semantic_fetch_now = Fetch

# Said where fetching the model of searches by meaning is asked while it is being removed from the user's folder.
semantic_fetch_removing = The model of searches by meaning is being removed: fetch it once its removal has ended

# Said where fetching the model of searches by meaning was cancelled.
semantic_fetch_stopped = Fetching the model of searches by meaning was stopped

# Said once the model of searches by meaning was fetched. The folders indexed are those of Settings › Index.
semantic_fetched = The model is in place: searches by meaning answer once the folders indexed are read

# A task in Activity: the model of searches by meaning downloaded from Skwir's copy. server: the website, as written (github.com).
semantic_fetching = Fetch the model of searches by meaning from { $server }

# Said where fetching the model of searches by meaning is asked again while it is under way.
semantic_fetching_already = The model of searches by meaning is being fetched already

# A task in Activity: the authors' original of the model of searches by meaning downloaded, to be made smaller here. server: the website, as written (huggingface.co).
semantic_fetching_original = Fetch the original of the model of searches by meaning from { $server }

# A task in Activity: the original model, downloaded, is made smaller on this computer.
semantic_making = Make the model of searches by meaning smaller

# How the model of searches by meaning stands, on its line in Settings › Index, beside its Fetch button: not fetched yet. It comes from Skwir's copy, or, where that fails, from its authors' original, larger, made smaller here. size and original_size: what each downloads; server and original: the websites, as written (github.com, huggingface.co).
semantic_model_absent = Not on this computer: { $size } from { $server }, or, where Skwir's copy cannot be had, its original, { $original_size } from { $original }

# How the model of searches by meaning stands, on its line in Settings › Index, beside its Fetch button: not fetched yet. size: what fetching it downloads; server: the website, as written (github.com).
semantic_model_absent_alone = Not on this computer: { $size } from { $server }

# How the model of searches by meaning stands, on its line in Settings › Index, beside its Fetch button: not fetched yet. It comes from its authors' original, made smaller on this computer, as the setting chooses. size: what it downloads; server: the website, as written (huggingface.co).
semantic_model_absent_original = Not on this computer: { $size } from { $server }, made smaller here

# How the model of searches by meaning stands, on its line in Settings › Index and › AI: it is being downloaded, which Activity shows.
semantic_model_fetching = Being fetched: Activity shows how far

# How the model of searches by meaning stands, on its line in Settings › Index: it is there and in use.
semantic_model_in_place = On this computer

# How the model of searches by meaning stands, on its line in Settings › Index and › AI: it is being deleted from the user's folder now.
semantic_model_removing = Being removed

# Why the model that searches by meaning could not be read, after "The model could not be read:": its folder was changed since Skwir found it (a package put another model there, or it was removed); it is looked for again when a window comes to the front. path: the model's folder.
semantic_model_replaced = { $path } no longer holds the model Skwir found

# Why the model that searches by meaning failed, said after what failed before it: the rows of its matrix could not be read from its file.
semantic_model_rows_unread = its rows could not be read

# Why searches by meaning find nothing: the model that makes the index of meaning is there but could not be read (damaged). error: what failed.
semantic_model_unread = The model could not be read: { $error }

# A setting's title on the Index page: the model that makes the index of meaning, with whether it is on this computer and a button fetching it.
semantic_models = Model

# What the Index page says of the model of searches by meaning.
semantic_models_description_first = Searches by meaning need this model on this computer.

# What a setting's description says after its first sentence, in its tooltip.
semantic_models_description_more = It is fetched once, when you ask, from the server chosen below: nothing else is sent or fetched.

# An action's title, in F1's list of actions and for agents: what the Index page lists of the model that searches by meaning (about:) need, and how it stands.
semantic_models_list = Model of Searches by Meaning

# Read by agents and in F1's list of actions. about: is written as is (the search's word); Fetch: the button's name, as the Index page shows it.
semantic_models_list_description = The model searches by meaning (about:) need, as the Index page lists it: its id, name, how it stands (on this computer, being fetched, not there, or why it could not be read) and whether Fetch is offered, from memory

# A field of a line in the list of models: the model's name.
semantic_models_name = Model

# A field of a line in the list of models: whether the model is on this computer, being fetched, or could not be read.
semantic_models_state = State

# Why fetching the model of searches by meaning failed: Skwir found no folder of its own data on this computer (its data home is not set and has no default).
semantic_no_data_folder = There is no data folder to put the model in

# Why searches by meaning find nothing: the model that makes the index of meaning is not on this computer yet. Fetching it is the plugin's command.
semantic_no_model = No model to find files by meaning: fetch it

# A setting's title on the AI page of the settings: the model that makes the index of meaning, with what it does, what it takes on disk and where it is.
semantic_packs = Model of the index of meaning

# What the AI page of the settings says of the model of searches by meaning.
semantic_packs_description_first = Searches by meaning need it on this computer, where it reads what files' names and texts mean.

# What a setting's description says after its first sentence, in its tooltip.
semantic_packs_description_more = It is fetched once, when you ask, into your data folder: nothing else is sent or fetched.

# An action's title, for agents: what Settings › AI lists of the model that searches by meaning (about:) need.
semantic_packs_list = Model of Searches by Meaning on This Computer

# Read by agents. about:, place, own, system and package are written as is; Fetch: the button's name, as Settings shows it.
semantic_packs_list_description = The model searches by meaning (about:) need, as Settings › AI lists it, from memory: its id and name; where it is on this computer, what it does, its size in bytes and whose folder it is in (`place`: own, system or package); elsewhere how it stands, and whether Fetch is offered

# A field of the model's line on the AI page: its name.
semantic_packs_name = Model

# A field of the model's line on the AI page: what it does, what it takes and whose folder it is in, or that it is not on this computer.
semantic_packs_state = Where it is

semantic_plugin_description = Searches by meaning (about:) find files by what their names say, in any of many languages: an index of their names' meaning, made by a model fetched once

semantic_plugin_title = Index of Meaning

# A question in a toast that stays, while the plugin of searches by meaning is on and its model is not on this computer. It comes from Skwir's copy, or, where that fails, from its authors' original, larger, made smaller here. size and original_size: what each downloads; server and original: the websites, as written (github.com, huggingface.co).
semantic_question = Searches by meaning need a model, { $size } from { $server }, or, where Skwir's copy cannot be had, its original, { $original_size } from { $original }: fetch it now?

# A question in a toast that stays, while the plugin of searches by meaning is on and its model is not on this computer. size: what fetching it downloads; server: the website, as written (github.com).
semantic_question_alone = Searches by meaning need a model, { $size } from { $server }: fetch it now?

# A question in a toast that stays, while the plugin of searches by meaning is on and its model is not on this computer. It comes from its authors' original, made smaller on this computer, as the setting chooses. size: what it downloads; server: the website, as written (huggingface.co).
semantic_question_original = Searches by meaning need a model, { $size } from { $server }, made smaller here: fetch it now?

# A button of the notice saying the model of searches by meaning is in place: read the folders indexed now.
semantic_read_now = Read Them Now

# An action's name, for agents and on Settings › AI as its line's Remove: delete the model that searches by meaning (about:) need from Skwir's data folder.
semantic_remove = Remove the Model of Searches by Meaning

# Under the model's line in Settings › AI once its Remove was clicked, which asks to be clicked again: what removing it does. model: the model's name, as its makers wrote it, quoted as a name is; size: what it takes on disk (63 MB).
semantic_remove_asks = Removing { $model } frees { $size } in your data folder: searches by meaning find nothing until it is fetched again.

# Read by agents. about:, semantic.packs, semantic.fetch and semantic.mb are written as is.
semantic_remove_description = Delete the model searches by meaning (about:) need from Skwir's data folder, by its id as `semantic.packs` lists it: it is let go of first, and searches by meaning find nothing until it is fetched again (`semantic.fetch`). The vectors made with it stay in the cache, kept for it: used again, and counted in the room of the index of meaning (`semantic.mb`), once it is fetched again; the first run of another model removes them. Never a model the system or a package installed, nor one being fetched

# Why the model of searches by meaning was not removed: it is being downloaded now.
semantic_remove_fetching = The model of searches by meaning is being fetched: remove it once its fetch has ended

# Why a model was not removed: the model named is not the one searches by meaning found on this computer. id: the model's id, as written (asked by an agent or a script).
semantic_remove_unknown = { $id } is not the model searches by meaning found

# Under the setting of the room for the index of meaning, on the Index page, while its indexes have taken all of it: the files they have not been handed yet are not added to them.
semantic_room_full = Full: files not indexed yet are left out, and searches by meaning look through their folders; raise the room to index them.

# A setting's title on the Index page: how many megabytes the index of what files' names mean may take in the cache.
semantic_room_mb = Room for the index of meaning

semantic_room_mb_description_first = In megabytes, in the cache.

# What a setting's description says after its first sentence, in its tooltip.
semantic_room_mb_description_more = Past it, nothing more is read for it until room is made.

# A heading of a section of the settings, on the Index page: the index of what files' names mean, which searches by meaning (about:) ask.
semantic_section = Index of meaning

# An item of the context menu's Find Similar: files whose names (and texts, where they are kept) mean what the selected file's do.
semantic_similar_meaning = By Meaning

# A setting's title on the Index page: which server the model of searches by meaning is fetched from.
semantic_source = Where the model comes from

# What the setting of where the model is fetched from says first.
semantic_source_description_first = Either way the model is the same, checked file by file.

# What a setting's description says after its first sentence, in its tooltip.
semantic_source_description_more = Where Skwir's copy cannot be had, the original is read and made smaller here.

# A choice of where the model of searches by meaning is fetched from: its authors' original, larger, made smaller on this computer. size: what it downloads; server: a website's name, as written (huggingface.co).
semantic_source_original = The original, { $size } from { $server }, made smaller here

# A choice of where the model of searches by meaning is fetched from: Skwir's own copy of it, made smaller, the original read where it cannot be had. size: what it downloads; server: a website's name, as written (github.com).
semantic_source_skwir = Skwir's copy, { $size } from { $server }
